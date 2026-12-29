// Win32 peer of capsule.rs. Only the UI thread owns HWNDs, hooks and tray state.
// Worker updates carry aggregate numbers or a verified host PID, never text,
// accounts or thread IDs.
#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <windowsx.h>
#include <dwmapi.h>
#include <shellapi.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

#include <cmath>

#include "docking.hpp"

using pacer_dock::Anchor;
using pacer_dock::ExpandedLayout;
using pacer_dock::Rect;
using pacer_dock::WindowCandidate;

struct Gauge {
    int ready, wait, attention, guard;
    double five, week;
    int64_t updated, freset, wreset, next;
    int stale;
};
static_assert(sizeof(Gauge) == 72, "Rust gauge ABI");

static HWND panel, bar;
static NOTIFYICONDATAW tray{};
static UINT restart;
static void (*navigate)(int);
static void (*clockChanged)();
static Gauge pending{}, gauge{};
static SRWLOCK gaugeLock = SRWLOCK_INIT;
static const UINT refresh = WM_APP + 10;
static const UINT trayClick = WM_APP + 11;
static const UINT hostChangedMsg = WM_APP + 12;
static const UINT_PTR timerAutoMini = 1;
static const UINT_PTR timerHostPoll = 2;

static bool testing, fixtureMode, persist, editing, trayAdded, mini;
static int prefs = 9, theme, lang;
static const wchar_t* settings;
static const wchar_t* appKey = L"Software\\Codex Pacer";

// Verified Codex desktop host state (geometry and Z-order only).
static volatile LONG pendingHostPid = 0;
static int hostPid = 0;
static HWND hostHwnd = nullptr;
static Rect targetFrame{};
static bool inHostRefresh = false;
static bool hooksInstalled = false;
static HWINEVENTHOOK hookLoc = nullptr;
static HWINEVENTHOOK hookMin = nullptr;
static HWINEVENTHOOK hookCloak = nullptr;
static HWINEVENTHOOK hookFg = nullptr;

// Docking, dropdown & drag state.
static Anchor anchor{1, 0.5, 0, 0};
static bool pendingDockRebase = false;
static bool hasDetachedPos = false;
static int detachedX = 0;
static int detachedY = 0;
static bool expanded = false;
static bool expandedUp = false;
static pacer_dock::DropdownFocus dropdownFocus;
static int lastRgnW = 0;
static int lastRgnH = 0;
static int lastRgnR = 0;
static bool dragging = false;
static bool dragMoved = false;
static int dragSnapEdge = 0;
static POINT dragDownScreen{};
static Rect dragStartRect{};
static Rect dragStartPanelRect{};

static DWORD get(const wchar_t* key, const wchar_t* name, DWORD fallback) {
    DWORD v = 0, n = sizeof(v);
    return RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, nullptr, &v, &n)
        == ERROR_SUCCESS ? v : fallback;
}
static void put(const wchar_t* key, const wchar_t* name, DWORD value) {
    RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD, &value, sizeof(value));
}
static int32_t getSigned(const wchar_t* key, const wchar_t* name, int32_t fallback) {
    return static_cast<int32_t>(get(key, name, static_cast<DWORD>(fallback)));
}
static void putSigned(const wchar_t* key, const wchar_t* name, int32_t value) {
    put(key, name, static_cast<DWORD>(value));
}

static unsigned dpiFor(HWND w) {
    if (w) {
        const UINT d = GetDpiForWindow(w);
        if (d > 0) return d;
    }
    return 96;
}
static int px(int n, unsigned dpi) {
    return MulDiv(n, static_cast<int>(dpi ? dpi : 96), 96);
}
static int px(int n) { return px(n, dpiFor(bar)); }

static Rect toRect(const RECT& r) {
    return Rect{r.left, r.top, r.right, r.bottom};
}
static Rect windowRect(HWND w) {
    RECT r{};
    if (!w || !GetWindowRect(w, &r)) return Rect{};
    return toRect(r);
}
static Rect visualBounds(HWND w) {
    RECT r{};
    if (w && SUCCEEDED(DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS, &r, sizeof(r)))) {
        const Rect out = toRect(r);
        if (!out.empty()) return out;
    }
    return windowRect(w);
}
static bool isCloaked(HWND w) {
    DWORD cloaked = 0;
    return SUCCEEDED(DwmGetWindowAttribute(w, DWMWA_CLOAKED, &cloaked, sizeof(cloaked)))
        && cloaked != 0;
}

static void saveDockState() {
    if (!persist || !settings) return;
    put(settings, L"Prefs", static_cast<DWORD>(prefs));
    put(settings, L"AnchorEdge", static_cast<DWORD>(anchor.edge));
    const double ratio = pacer_dock::unit(anchor.ratio);
    put(settings, L"AnchorRatio", static_cast<DWORD>(std::llround(ratio * 10000.0)));
    putSigned(settings, L"AnchorOffsetX", static_cast<int32_t>(anchor.offsetX));
    putSigned(settings, L"AnchorOffsetY", static_cast<int32_t>(anchor.offsetY));
    put(settings, L"PendingRebase", pendingDockRebase ? 1u : 0u);
    put(settings, L"HasDetached", hasDetachedPos ? 1u : 0u);
    putSigned(settings, L"DetachedX", static_cast<int32_t>(detachedX));
    putSigned(settings, L"DetachedY", static_cast<int32_t>(detachedY));
}

static void loadDockState() {
    const int savedEdge = static_cast<int>(get(settings, L"AnchorEdge", (prefs & 64) ? 0 : 1));
    anchor.edge = (savedEdge == 1 || savedEdge == 3) ? savedEdge : ((prefs & 64) ? 0 : 1);
    if (prefs & 64) anchor.edge = 0;
    else if (anchor.edge == 0) anchor.edge = 1;
    const DWORD ratioScaled = get(settings, L"AnchorRatio", 5000);
    anchor.ratio = pacer_dock::unit(static_cast<double>(ratioScaled) / 10000.0);
    anchor.offsetX = getSigned(settings, L"AnchorOffsetX", 0);
    anchor.offsetY = getSigned(settings, L"AnchorOffsetY", 0);
    pendingDockRebase = get(settings, L"PendingRebase", 0) != 0;
    hasDetachedPos = get(settings, L"HasDetached", 0) != 0;
    detachedX = getSigned(settings, L"DetachedX", 0);
    detachedY = getSigned(settings, L"DetachedY", 0);
}

struct MonitorList {
    Rect areas[32]{};
    size_t count = 0;
};
static BOOL CALLBACK collectMonitorProc(HMONITOR mon, HDC, LPRECT, LPARAM lp) {
    auto* list = reinterpret_cast<MonitorList*>(lp);
    if (list->count >= 32) return FALSE;
    MONITORINFO mi{sizeof(mi)};
    if (GetMonitorInfoW(mon, &mi)) {
        list->areas[list->count++] = toRect(mi.rcWork);
    }
    return TRUE;
}
static Rect monitorWorkForRect(const Rect& r) {
    RECT winRect{r.left, r.top, r.right, r.bottom};
    HMONITOR mon = MonitorFromRect(&winRect, MONITOR_DEFAULTTONEAREST);
    MONITORINFO mi{sizeof(mi)};
    if (mon && GetMonitorInfoW(mon, &mi)) return toRect(mi.rcWork);
    return toRect(mi.rcWork);
}
static Rect currentHostWork() {
    if (targetFrame.empty()) return Rect{};
    MonitorList list{};
    EnumDisplayMonitors(nullptr, nullptr, collectMonitorProc, reinterpret_cast<LPARAM>(&list));
    const Rect usable = pacer_dock::usableHost(targetFrame, list.areas, list.count);
    return usable.empty() ? monitorWorkForRect(targetFrame) : usable;
}
static Rect currentHostMonitorWork() {
    if (targetFrame.empty()) return monitorWorkForRect(Rect{0, 0, 1, 1});
    const Rect hostWork = currentHostWork();
    return monitorWorkForRect(hostWork.empty() ? targetFrame : hostWork);
}
static unsigned activeBarDpi() {
    if (!(prefs & 64) && anchor.edge != 0 && hostHwnd && !targetFrame.empty()) {
        return dpiFor(hostHwnd);
    }
    return dpiFor(bar);
}

struct HostSearch {
    DWORD pid = 0;
    WindowCandidate candidates[64]{};
    size_t count = 0;
};
static BOOL CALLBACK enumHostProc(HWND hwnd, LPARAM lp) {
    auto* search = reinterpret_cast<HostSearch*>(lp);
    if (search->count >= 64) return FALSE;
    DWORD wpid = 0;
    GetWindowThreadProcessId(hwnd, &wpid);
    if (wpid != search->pid) return TRUE;
    if (!IsWindowVisible(hwnd) || IsIconic(hwnd)) return TRUE;
    if (GetWindow(hwnd, GW_OWNER) != nullptr) return TRUE;
    if (GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW) return TRUE;
    if (isCloaked(hwnd)) return TRUE;
    const Rect frame = visualBounds(hwnd);
    if (frame.empty()) return TRUE;
    const unsigned dpi = dpiFor(hwnd);
    if (frame.width() < px(416, dpi) || frame.height() < px(260, dpi)) return TRUE;
    search->candidates[search->count++] = WindowCandidate{reinterpret_cast<uintptr_t>(hwnd), frame};
    return TRUE;
}
static void readHostFrame() {
    if (fixtureMode || testing || hostPid <= 0) {
        hostHwnd = nullptr;
        targetFrame = Rect{};
        return;
    }
    HostSearch search{};
    search.pid = static_cast<DWORD>(hostPid);
    EnumWindows(enumHostProc, reinterpret_cast<LPARAM>(&search));
    const WindowCandidate picked = pacer_dock::chooseWorkspace(search.candidates, search.count, 1, 1);
    hostHwnd = reinterpret_cast<HWND>(picked.handle);
    targetFrame = picked.frame;
}

static DWORD foregroundPid() {
    HWND fg = GetForegroundWindow();
    if (!fg) return 0;
    DWORD fgPid = 0;
    GetWindowThreadProcessId(fg, &fgPid);
    return fgPid;
}
static bool isDockForeground() {
    const DWORD fgPid = foregroundPid();
    return fgPid == GetCurrentProcessId() || (hostPid > 0 && fgPid == static_cast<DWORD>(hostPid));
}
static bool shouldBeTopmost() {
    if ((prefs & 8) != 0) return true;
    return hostHwnd != nullptr && !targetFrame.empty() && isDockForeground();
}
static COLORREF themeBorderColor() {
    if (theme == 1) return RGB(229, 225, 216);
    if (theme == 2) return RGB(226, 232, 240);
    if (theme == 3) return RGB(28, 28, 28);
    return RGB(49, 61, 82);
}
static void applyPanelDwmTheme() {
    if (!panel || testing) return;
    const BOOL darkMode = (theme == 1 || theme == 2 || theme == 3) ? FALSE : TRUE;
    DwmSetWindowAttribute(panel, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &darkMode, sizeof(darkMode));
    const COLORREF border = themeBorderColor();
    DwmSetWindowAttribute(panel, 34 /* DWMWA_BORDER_COLOR */, &border, sizeof(border));
}
static void styleDropdownPanel() {
    if (!panel || testing) return;
    LONG_PTR style = GetWindowLongPtrW(panel, GWL_STYLE);
    style &= ~(WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_BORDER);
    style |= WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
    SetWindowLongPtrW(panel, GWL_STYLE, style);
    LONG_PTR ex = GetWindowLongPtrW(panel, GWL_EXSTYLE);
    ex |= WS_EX_TOOLWINDOW;
    ex &= ~WS_EX_APPWINDOW;
    SetWindowLongPtrW(panel, GWL_EXSTYLE, ex);
    const DWORD cornerRound = 2; // DWMWCP_ROUND
    DwmSetWindowAttribute(panel, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &cornerRound, sizeof(cornerRound));
    applyPanelDwmTheme();
    SetWindowPos(panel, nullptr, 0, 0, 0, 0,
        SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
}

// Walk GW_HWNDPREV from `hostHwnd` with no window-count limit to find the
// nearest non-topmost window directly above Codex (skipping our own windows).
static HWND insertAfterAboveHost(HWND host, HWND selfBar, HWND selfPanel, bool* barAboveHost, bool* obscured) {
    *barAboveHost = false;
    *obscured = false;
    HWND insertAfter = nullptr;
    const Rect barRect = windowRect(selfBar);
    bool seenBar = false;
    for (HWND cur = GetWindow(host, GW_HWNDPREV); cur != nullptr; cur = GetWindow(cur, GW_HWNDPREV)) {
        if (cur == selfBar) {
            seenBar = true;
            *barAboveHost = true;
            continue;
        }
        if (cur == selfPanel) continue;
        const LONG_PTR ex = GetWindowLongPtrW(cur, GWL_EXSTYLE);
        if (ex & WS_EX_TOPMOST) continue;
        if (!insertAfter) insertAfter = cur;
        if (!seenBar && IsWindowVisible(cur) && !isCloaked(cur)) {
            if (!barRect.empty() && barRect.intersects(visualBounds(cur))) {
                *obscured = true;
            }
        }
    }
    return insertAfter;
}

static void syncOrder(bool wantVisible) {
    if (!bar || !wantVisible) return;
    const bool wantTopmost = shouldBeTopmost();
    const bool barTopmost = (GetWindowLongPtrW(bar, GWL_EXSTYLE) & WS_EX_TOPMOST) != 0;
    const bool panelVisible = expanded && !testing && panel && IsWindowVisible(panel);
    const bool panelTopmost = panelVisible && (GetWindowLongPtrW(panel, GWL_EXSTYLE) & WS_EX_TOPMOST) != 0;
    const UINT zFlags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER;

    if (wantTopmost) {
        if (panelVisible && !panelTopmost) {
            SetWindowPos(panel, HWND_TOPMOST, 0, 0, 0, 0, zFlags);
        }
        if (!barTopmost || (panelVisible && GetWindow(panel, GW_HWNDPREV) != bar)) {
            // Keep bar directly above panel in the topmost band without hiding either.
            SetWindowPos(bar, HWND_TOPMOST, 0, 0, 0, 0, zFlags);
        }
        return;
    }

    if (!hostHwnd || targetFrame.empty() || !IsWindow(hostHwnd)) {
        if (panelVisible && panelTopmost) {
            SetWindowPos(panel, HWND_NOTOPMOST, 0, 0, 0, 0, zFlags);
        }
        if (barTopmost) {
            SetWindowPos(bar, HWND_NOTOPMOST, 0, 0, 0, 0, zFlags);
        }
        return;
    }

    bool barAboveHost = false;
    bool obscured = false;
    HWND insertAfter = insertAfterAboveHost(hostHwnd, bar, panelVisible ? panel : nullptr, &barAboveHost, &obscured);
    if (!barTopmost && !panelTopmost && barAboveHost && !obscured) return;

    if (panelVisible && panelTopmost) {
        SetWindowPos(panel, HWND_NOTOPMOST, 0, 0, 0, 0, zFlags);
    }
    if (barTopmost) {
        SetWindowPos(bar, HWND_NOTOPMOST, 0, 0, 0, 0, zFlags);
    }
    HWND targetInsert = insertAfter ? insertAfter : HWND_TOP;
    SetWindowPos(bar, targetInsert, 0, 0, 0, 0, zFlags);
    if (panelVisible) {
        SetWindowPos(panel, bar, 0, 0, 0, 0, zFlags);
    }
}

static void updateRoundRegion(int w, int h, int radius) {
    if (w == lastRgnW && h == lastRgnH && radius == lastRgnR) return;
    lastRgnW = w;
    lastRgnH = h;
    lastRgnR = radius;
    SetWindowRgn(bar, CreateRoundRectRgn(0, 0, w + 1, h + 1, radius, radius), TRUE);
}

extern "C" int PacerCanHide() {
    return testing || trayAdded || (bar && !(prefs & 16));
}
extern "C" int PacerAddEnabled() { return gauge.ready && !editing && !gauge.stale; }

static void layout() {
    if (!bar) return;
    const bool hostVisible = fixtureMode || !targetFrame.empty();
    const bool wantVisible = !testing && ((expanded && panel != nullptr) || (!(prefs & 16) && ((prefs & 8) || hostVisible)));
    const unsigned dpi = activeBarDpi();
    const bool isMini = mini && !expanded;
    const int compactW = px(isMini ? 104 : (prefs & 3) == 0 ? 238 : 310, dpi);
    const int barH = px(!isMini && (prefs & 3) == 2 ? 68 : 42, dpi);
    const Rect current = windowRect(bar);
    Rect baseBar{current.left, current.top, current.left + compactW, current.top + barH};
    Rect hostWork{};
    Rect screenWork{};
    bool rebased = false;

    const bool docked = !(prefs & 64) && anchor.edge != 0;
    if (docked && !targetFrame.empty()) {
        hostWork = currentHostWork();
        screenWork = currentHostMonitorWork();
        if (!hostWork.empty()) {
            if (pendingDockRebase && !dragging) {
                anchor = pacer_dock::anchorForBar(hostWork, baseBar, anchor.edge, dpi);
                pendingDockRebase = false;
                rebased = true;
            }
            baseBar = pacer_dock::constrainRect(
                pacer_dock::dockedRect(hostWork, compactW, barH, anchor, dpi),
                screenWork);
        }
    } else if (prefs & 64) {
        if (hasDetachedPos) {
            baseBar = Rect{detachedX, detachedY, detachedX + compactW, detachedY + barH};
        } else if (current.empty()) {
            const Rect work = monitorWorkForRect(Rect{0, 0, 1, 1});
            baseBar = Rect{work.right - compactW - px(16, dpi), work.top + px(16, dpi),
                           work.right - px(16, dpi), work.top + px(16, dpi) + barH};
        }
        screenWork = monitorWorkForRect(baseBar);
        baseBar = pacer_dock::constrainRect(baseBar, screenWork);
    } else {
        // Docked preference is on, but host is currently unavailable/minimized.
        // Keep the current visible position inside its monitor work area.
        if (current.empty()) {
            const Rect work = monitorWorkForRect(Rect{0, 0, 1, 1});
            baseBar = Rect{work.right - compactW - px(16, dpi), work.top + px(16, dpi),
                           work.right - px(16, dpi), work.top + px(16, dpi) + barH};
        }
        screenWork = monitorWorkForRect(baseBar);
        baseBar = pacer_dock::constrainRect(baseBar, screenWork);
    }

    Rect targetBar = baseBar;
    Rect targetPanel{};
    const bool showDropdown = expanded && !testing && panel != nullptr;
    if (showDropdown) {
        const int expandW = px(430, dpi);
        const int expandH = px(560, dpi);
        const int minPanelH = px(420, dpi);
        const int gap = px(4, dpi);
        // Keep centered bars horizontally centered as they widen for the dropdown.
        Rect seed = baseBar;
        if (docked && !hostWork.empty() && anchor.ratio > 0.3 && anchor.ratio < 0.7) {
            const int cx = baseBar.midX();
            seed = Rect{cx - expandW / 2, baseBar.top, cx + expandW / 2, baseBar.bottom};
        }
        const ExpandedLayout ex = pacer_dock::computeExpandedLayout(
            seed, expandW, expandH, minPanelH, gap, hostWork, screenWork, docked ? anchor.edge : 0);
        targetBar = ex.bar;
        targetPanel = ex.panel;
        expandedUp = ex.expandUp;
    } else {
        expandedUp = (anchor.edge == 3);
    }

    const int w = targetBar.width();
    const int h = targetBar.height();
    const bool wantTopmost = shouldBeTopmost();
    const bool isCurrentlyTopmost = (GetWindowLongPtrW(bar, GWL_EXSTYLE) & WS_EX_TOPMOST) != 0;
    UINT flags = SWP_NOACTIVATE | (wantVisible ? SWP_SHOWWINDOW : SWP_HIDEWINDOW);
    HWND zOrder = wantTopmost ? HWND_TOPMOST : HWND_NOTOPMOST;
    if (!wantTopmost && !isCurrentlyTopmost && wantVisible && hostHwnd && !targetFrame.empty()) {
        flags |= SWP_NOZORDER;
    }
    const bool geometryChanged = !targetBar.same(current);
    const bool visibilityChanged = (IsWindowVisible(bar) != 0) != wantVisible;
    if (geometryChanged || visibilityChanged || wantTopmost != isCurrentlyTopmost) {
        SetWindowPos(bar, zOrder, targetBar.left, targetBar.top, w, h, flags);
        updateRoundRegion(w, h, px(24, dpi));
        InvalidateRect(bar, nullptr, FALSE);
    }
    if (showDropdown && !targetPanel.empty()) {
        const Rect curPanel = windowRect(panel);
        if (!targetPanel.same(curPanel)) {
            SetWindowPos(panel, nullptr, targetPanel.left, targetPanel.top,
                targetPanel.width(), targetPanel.height(),
                SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    if (wantVisible) syncOrder(true);
    if (rebased) saveDockState();
}

static void checkDropdownFocus(bool foregroundEvent, bool lostWindow) {
    const bool active = hostPid > 0 && foregroundPid() == static_cast<DWORD>(hostPid);
    if (dropdownFocus.update(active, foregroundEvent, lostWindow, (prefs & 8) != 0,
                             expanded, editing) && navigate) {
        navigate(6); // Retain the Rust-side guard check before hiding the panel.
    }
}

static void refreshHostState() {
    if (inHostRefresh || dragging || testing || fixtureMode) return;
    inHostRefresh = true;
    const HWND prevHwnd = hostHwnd;
    const Rect prevFrame = targetFrame;
    readHostFrame();
    checkDropdownFocus(false, prevHwnd && !hostHwnd);
    const bool changed = (hostHwnd != prevHwnd) || !targetFrame.same(prevFrame);
    if (changed) {
        layout();
    } else if (!(prefs & 16) && ((prefs & 8) || !targetFrame.empty())) {
        syncOrder(true);
    }
    inHostRefresh = false;
}

static void CALLBACK winEventProc(
    HWINEVENTHOOK,
    DWORD event,
    HWND hwnd,
    LONG idObject,
    LONG idChild,
    DWORD,
    DWORD
) {
    if (!bar || testing || fixtureMode || dragging) return;
    if (event == EVENT_SYSTEM_FOREGROUND) {
        // The user may have visited another app between Pacer and Codex.
        // Ignore stale callbacks referring to a no-longer-foreground HWND.
        checkDropdownFocus(hwnd != nullptr && hwnd == GetForegroundWindow(), false);
        if (!(prefs & 16) || expanded) {
            syncOrder(true);
        }
        return;
    }
    if (idObject != OBJID_WINDOW || idChild != CHILDID_SELF) return;
    if (hostHwnd && hwnd && hwnd != hostHwnd) {
        DWORD wpid = 0;
        GetWindowThreadProcessId(hwnd, &wpid);
        if (wpid != static_cast<DWORD>(hostPid)) return;
    }
    refreshHostState();
}

static void unhookHostEvents() {
    if (hookLoc) { UnhookWinEvent(hookLoc); hookLoc = nullptr; }
    if (hookMin) { UnhookWinEvent(hookMin); hookMin = nullptr; }
    if (hookCloak) { UnhookWinEvent(hookCloak); hookCloak = nullptr; }
    if (hookFg) { UnhookWinEvent(hookFg); hookFg = nullptr; }
    hooksInstalled = false;
    if (bar) KillTimer(bar, timerHostPoll);
}

static void applyHostPid(int pid) {
    const int normalized = pid > 0 ? pid : 0;
    if (normalized == hostPid && (normalized == 0 || hooksInstalled)) return;
    unhookHostEvents();
    const bool hadHost = hostHwnd != nullptr;
    hostPid = normalized;
    hostHwnd = nullptr;
    targetFrame = Rect{};
    if (bar && !testing && !fixtureMode && hostPid > 0) {
        const DWORD flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        hookLoc = SetWinEventHook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE,
            nullptr, winEventProc, static_cast<DWORD>(hostPid), 0, flags);
        hookMin = SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND,
            nullptr, winEventProc, static_cast<DWORD>(hostPid), 0, flags);
        hookCloak = SetWinEventHook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED,
            nullptr, winEventProc, static_cast<DWORD>(hostPid), 0, flags);
        hookFg = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND,
            nullptr, winEventProc, 0, 0, flags);
        hooksInstalled = true;
        SetTimer(bar, timerHostPoll, 250, nullptr);
        readHostFrame();
    }
    dropdownFocus.hostActive = hostPid > 0 && foregroundPid() == static_cast<DWORD>(hostPid);
    if (bar && !testing) {
        checkDropdownFocus(false, hadHost && !hostHwnd);
        layout();
    }
}

static void summary(wchar_t* text, size_t n) {
    if (!gauge.ready || gauge.stale) {
        swprintf_s(text, n, L"Codex Pacer   %s", gauge.stale ? (lang ? L"Stale" : L"已过期") :
                   (lang ? L"Waiting" : L"等待连接"));
        return;
    }
    swprintf_s(text, n, L"5h  %.0f%%     %s  %.0f%%",
        prefs & 4 ? 100 - gauge.five : gauge.five,
        lang ? L"7d" : L"周",
        prefs & 4 ? 100 - gauge.week : gauge.week);
}

static void paint(HWND w) {
    PAINTSTRUCT ps;
    HDC dc = BeginPaint(w, &ps);
    RECT r;
    GetClientRect(w, &r);
    const unsigned dpi = dpiFor(w);
    const COLORREF accents[] = {
        RGB(91, 229, 183), RGB(255, 197, 129), RGB(171, 216, 140),
        RGB(255, 212, 77), RGB(81, 243, 121), RGB(139, 175, 255)
    };
    const COLORREF accent = gauge.attention ? RGB(255, 161, 110) : accents[theme];
    const COLORREF borderColor = dragSnapEdge != 0 ? accent : RGB(49, 61, 82);
    const int rad = px(24, dpi);
    HBRUSH bg = CreateSolidBrush(RGB(24, 31, 43));
    HPEN pen = CreatePen(PS_SOLID, dragSnapEdge != 0 ? px(2, dpi) : 1, borderColor);
    auto oldBrush = SelectObject(dc, bg);
    auto oldPen = SelectObject(dc, pen);
    RoundRect(dc, 0, 0, r.right, r.bottom, rad, rad);
    SelectObject(dc, oldPen);
    SelectObject(dc, oldBrush);
    DeleteObject(pen);
    DeleteObject(bg);

    SetBkMode(dc, TRANSPARENT);
    HFONT font = CreateFontW(-px(14, dpi), 0, 0, 0, FW_SEMIBOLD, 0, 0, 0, DEFAULT_CHARSET,
        0, 0, CLEARTYPE_QUALITY, 0, L"Microsoft YaHei UI");
    auto old = SelectObject(dc, font);
    wchar_t text[128];
    summary(text, 128);
    SetTextColor(dc, accent);
    TextOutW(dc, px(11, dpi), px(10, dpi), gauge.guard ? L"Ⅱ" : L"●", 1);
    if (mini) {
        if (gauge.ready && !gauge.stale) swprintf_s(text, L"%.0f%%", std::min(gauge.five, gauge.week));
        else wcscpy_s(text, L"Pacer");
    }
    SetTextColor(dc, RGB(244, 246, 251));
    TextOutW(dc, px(32, dpi), px(10, dpi), text, lstrlenW(text));
    if (!mini && (prefs & 3) != 0) {
        swprintf_s(text, L"× %d", gauge.wait);
        SetTextColor(dc, RGB(174, 191, 210));
        TextOutW(dc, px(209, dpi), px(10, dpi), text, lstrlenW(text));
    }
    if (!mini && PacerAddEnabled()) {
        SetTextColor(dc, accent);
        TextOutW(dc, r.right - px(30, dpi), px(10, dpi), L"＋", 1);
    }
    if (!mini) {
        SetTextColor(dc, RGB(174, 191, 210));
        const wchar_t* chevron = expanded ? (expandedUp ? L"▾" : L"▴") : (expandedUp ? L"▴" : L"▾");
        const int cx = PacerAddEnabled() ? r.right - px(52, dpi) : r.right - px(28, dpi);
        TextOutW(dc, cx, px(10, dpi), chevron, 1);
    }
    if (!mini && (prefs & 3) == 2 && gauge.ready && !gauge.stale) {
        struct tm a{}, b{};
        if (!_localtime64_s(&a, &gauge.freset) && !_localtime64_s(&b, &gauge.wreset)) {
            swprintf_s(text, L"%s    %02d:%02d     %02d/%02d  %02d:%02d",
                lang ? L"Resets" : L"重置",
                a.tm_hour, a.tm_min, b.tm_mon + 1, b.tm_mday, b.tm_hour, b.tm_min);
            TextOutW(dc, px(32, dpi), px(36, dpi), text, lstrlenW(text));
        }
    }
    SelectObject(dc, old);
    DeleteObject(font);
    EndPaint(w, &ps);
}

static void finishDrag(bool commit) {
    if (!dragging) return;
    dragging = false;
    const bool moved = dragMoved;
    dragMoved = false;
    const bool hadSnap = dragSnapEdge != 0;
    dragSnapEdge = 0;
    if (GetCapture() == bar) ReleaseCapture();
    if (hadSnap && bar) InvalidateRect(bar, nullptr, FALSE);
    if (!moved) {
        if (commit && navigate) navigate(expanded ? 7 : 0);
        return;
    }
    Rect dropped = windowRect(bar);
    dropped = pacer_dock::constrainRect(dropped, monitorWorkForRect(dropped));
    // Dragging never toggles the detach preference bit (prefs & 64).
    if (!(prefs & 64)) {
        readHostFrame();
        const Rect hostWork = currentHostWork();
        if (!hostWork.empty()) {
            const unsigned dpi = activeBarDpi();
            const Anchor nearest = pacer_dock::nearestEdge(hostWork, dropped, px(22, dpi));
            const int chosenEdge = nearest.edge ? nearest.edge : (anchor.edge ? anchor.edge : 1);
            anchor = pacer_dock::anchorForBar(hostWork, dropped, chosenEdge, dpi);
            pendingDockRebase = false;
        } else {
            if (anchor.edge == 0) anchor.edge = 1;
            pendingDockRebase = true;
        }
    } else {
        detachedX = dropped.left;
        detachedY = dropped.top;
        hasDetachedPos = true;
    }
    saveDockState();
    layout();
    if (navigate) navigate(9);
}

extern "C" void PacerCapsuleSet(int value) {
    const Rect before = bar ? windowRect(bar) : Rect{};
    const bool detach = (value & 64) != 0;
    const bool reattach = !detach && anchor.edge == 0;
    prefs = value;
    if (detach) {
        if (!before.empty()) {
            detachedX = before.left;
            detachedY = before.top;
            hasDetachedPos = true;
        }
        anchor = Anchor{0, 0.5, 0, 0};
        pendingDockRebase = false;
    } else if (reattach) {
        const Rect hostWork = currentHostWork();
        const Rect screenWork = before.empty()
            ? monitorWorkForRect(Rect{0, 0, 1, 1})
            : monitorWorkForRect(before);
        anchor.edge = pacer_dock::pickVerticalEdge(before, hostWork, screenWork);
        pendingDockRebase = true;
    }
    if (persist) saveDockState();
    if (!bar) return;
    mini = false;
    SetTimer(bar, timerAutoMini, 8000, nullptr);
    layout();
}

extern "C" void PacerSetHostPid(int pid) {
    InterlockedExchange(&pendingHostPid, pid > 0 ? pid : 0);
    if (bar) PostMessageW(bar, hostChangedMsg, 0, 0);
}

static void menu() {
    HMENU m = CreatePopupMenu();
    AppendMenuW(m, MF_STRING, 10, lang ? L"Open Codex Pacer" : L"打开 Codex Pacer");
    AppendMenuW(m, MF_STRING | (PacerAddEnabled() ? 0 : MF_GRAYED), 1,
        lang ? L"New message" : L"新建定时消息");
    AppendMenuW(m, MF_STRING | ((prefs & 64) ? 0 : MF_CHECKED), 64,
        lang ? ((prefs & 64) ? L"Resume following (in place)" : L"Detach from Codex")
             : ((prefs & 64) ? L"恢复吸附（原位）" : L"解除吸附"));
    AppendMenuW(m, MF_STRING | (prefs & 16 ? 0 : MF_CHECKED), 3,
        lang ? L"Floating bar" : L"显示浮窗");
    AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(m, MF_STRING, 4, lang ? L"Quit" : L"退出");
    POINT p;
    GetCursorPos(&p);
    SetForegroundWindow(bar);
    int id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, bar, nullptr);
    DestroyMenu(m);
    PostMessageW(bar, WM_NULL, 0, 0);
    if (id == 3) { PacerCapsuleSet(prefs ^ 16); navigate(9); }
    else if (id == 64) { PacerCapsuleSet(prefs ^ 64); navigate(9); }
    else if (id) navigate(id == 10 ? 0 : id);
}

static LRESULT CALLBACK proc(HWND w, UINT msg, WPARAM wp, LPARAM lp) {
    if (restart && msg == restart && !testing) {
        trayAdded = !!Shell_NotifyIconW(NIM_ADD, &tray);
        return 0;
    }
    switch (msg) {
    case hostChangedMsg:
        applyHostPid(static_cast<int>(InterlockedCompareExchange(&pendingHostPid, 0, 0)));
        return 0;
    case refresh:
        AcquireSRWLockShared(&gaugeLock);
        gauge = pending;
        ReleaseSRWLockShared(&gaugeLock);
        if (bar && !testing) layout();
        InvalidateRect(w, nullptr, FALSE);
        if (trayAdded) {
            summary(tray.szTip, ARRAYSIZE(tray.szTip));
            Shell_NotifyIconW(NIM_MODIFY, &tray);
        }
        return 0;
    case WM_ERASEBKGND:
        return 1;
    case WM_PAINT:
        paint(w);
        return 0;
    case WM_TIMECHANGE:
    case WM_POWERBROADCAST:
        if (msg != WM_POWERBROADCAST || wp == PBT_APMRESUMEAUTOMATIC) {
            _tzset();
            if (clockChanged) clockChanged();
        }
        return TRUE;
    case WM_DISPLAYCHANGE:
    case WM_DPICHANGED:
        if (bar) {
            readHostFrame();
            layout();
        }
        return 0;
    case trayClick:
        if (lp == WM_LBUTTONUP) navigate(0);
        if (lp == WM_RBUTTONUP) menu();
        return 0;
    case WM_RBUTTONUP:
        menu();
        return 0;
    case WM_MOUSEMOVE:
        if (dragging) {
            POINT p{};
            GetCursorPos(&p);
            const int dx = p.x - dragDownScreen.x;
            const int dy = p.y - dragDownScreen.y;
            if (!dragMoved && std::hypot(static_cast<double>(dx), static_cast<double>(dy)) < 3.0) {
                return 0;
            }
            dragMoved = true;
            int x = dragStartRect.left + dx;
            int y = dragStartRect.top + dy;
            const int wBar = dragStartRect.width();
            const int hBar = dragStartRect.height();
            const int prevSnap = dragSnapEdge;
            if (!(prefs & 64) && !targetFrame.empty()) {
                const Rect hostWork = currentHostWork();
                if (!hostWork.empty()) {
                    const unsigned dpi = activeBarDpi();
                    int snapDeltaY = 0;
                    const Rect rawBar{x, y, x + wBar, y + hBar};
                    dragSnapEdge = pacer_dock::innerEdgeSnap(
                        hostWork, rawBar, &snapDeltaY, dragSnapEdge, px(18, dpi), px(20, dpi));
                    y += snapDeltaY;
                } else {
                    dragSnapEdge = 0;
                }
            } else {
                dragSnapEdge = 0;
            }
            SetWindowPos(w, nullptr, x, y, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE);
            if (expanded && !testing && panel && IsWindowVisible(panel) && !dragStartPanelRect.empty()) {
                const int panelX = dragStartPanelRect.left + (x - dragStartRect.left);
                const int panelY = dragStartPanelRect.top + (y - dragStartRect.top);
                SetWindowPos(panel, nullptr, panelX, panelY, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE);
            }
            if (dragSnapEdge != prevSnap) InvalidateRect(w, nullptr, FALSE);
            return 0;
        }
        if (mini) { mini = false; layout(); }
        SetTimer(w, timerAutoMini, 8000, nullptr);
        return 0;
    case WM_TIMER:
        if (wp == timerHostPoll) {
            refreshHostState();
            return 0;
        }
        if (wp == timerAutoMini && !dragging && !expanded) {
            POINT p;
            GetCursorPos(&p);
            if ((prefs & 128) && WindowFromPoint(p) != w && !gauge.attention) {
                mini = true;
                layout();
                KillTimer(w, timerAutoMini);
            }
        }
        return 0;
    case WM_LBUTTONDOWN: {
        RECT r;
        GetClientRect(w, &r);
        if (!mini && GET_X_LPARAM(lp) > r.right - px(42) && PacerAddEnabled()) {
            navigate(1);
            return 0;
        }
        GetCursorPos(&dragDownScreen);
        dragStartRect = windowRect(w);
        dragStartPanelRect = (expanded && !testing && panel) ? windowRect(panel) : Rect{};
        dragging = true;
        dragMoved = false;
        dragSnapEdge = 0;
        SetCapture(w);
        return 0;
    }
    case WM_LBUTTONUP:
        if (dragging) {
            finishDrag(true);
            return 0;
        }
        break;
    case WM_CAPTURECHANGED:
        if (dragging) {
            finishDrag(false);
            return 0;
        }
        break;
    case WM_CLOSE:
        navigate(4);
        return 0;
    case WM_DESTROY:
        unhookHostEvents();
        if (trayAdded) Shell_NotifyIconW(NIM_DELETE, &tray);
        return 0;
    }
    return DefWindowProcW(w, msg, wp, lp);
}

extern "C" void PacerStartCapsule(void* window, int fixture, int save, int test, void (*action)(int)) {
    panel = (HWND)window;
    navigate = action;
    fixtureMode = fixture != 0;
    testing = test != 0;
    persist = save != 0;
    settings = fixture ? L"Software\\Codex Pacer\\Demo" : appKey;
    if (persist) {
        prefs = get(settings, L"Prefs", 9) & 255;
        theme = get(settings, L"Theme", 0) % 6;
        lang = get(settings, L"Lang", 0) & 1;
        loadDockState();
    } else {
        anchor = Anchor{(prefs & 64) ? 0 : 1, 0.5, 0, 0};
        pendingDockRebase = false;
        hasDetachedPos = false;
    }
    WNDCLASSW wc{};
    wc.lpfnWndProc = proc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.lpszClassName = L"CodexPacerQuota";
    RegisterClassW(&wc);
    const Rect work = monitorWorkForRect(Rect{0, 0, 1, 1});
    const int initW = 310;
    const int initH = 42;
    const int initX = hasDetachedPos ? detachedX : work.right - initW - 16;
    const int initY = hasDetachedPos ? detachedY : work.top + 16;
    bar = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, wc.lpszClassName, L"Codex Pacer",
        WS_POPUP, initX, initY, initW, initH, nullptr, nullptr, wc.hInstance, nullptr);
    if (!bar) return;
    if (!testing) {
        styleDropdownPanel();
        restart = RegisterWindowMessageW(L"TaskbarCreated");
        tray.cbSize = sizeof(tray);
        tray.hWnd = bar;
        tray.uID = 1;
        tray.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        tray.uCallbackMessage = trayClick;
        wchar_t exe[MAX_PATH]{};
        if (GetModuleFileNameW(nullptr, exe, MAX_PATH) < MAX_PATH) {
            tray.hIcon = ExtractIconW(wc.hInstance, exe, 0);
        }
        if ((UINT_PTR)tray.hIcon <= 1) tray.hIcon = LoadIconW(nullptr, IDI_APPLICATION);
        wcscpy_s(tray.szTip, L"Codex Pacer");
        trayAdded = !!Shell_NotifyIconW(NIM_ADD, &tray);
        SetTimer(bar, timerAutoMini, 8000, nullptr);
        const int initialHost = static_cast<int>(InterlockedCompareExchange(&pendingHostPid, 0, 0));
        if (initialHost > 0 && !fixtureMode) applyHostPid(initialHost);
    }
    layout();
}

extern "C" void PacerShowGauge(Gauge v) {
    AcquireSRWLockExclusive(&gaugeLock);
    pending = v;
    ReleaseSRWLockExclusive(&gaugeLock);
    if (bar) PostMessageW(bar, refresh, 0, 0);
}
extern "C" int PacerCapsulePrefs() { return prefs; }
extern "C" int PacerCapsuleTheme() { return theme; }
extern "C" void PacerPreparePresent() {
    if (testing || !bar || !panel) return;
    if (hostPid > 0 && !fixtureMode) readHostFrame();
    expanded = true;
    mini = false;
    dropdownFocus.hostActive = hostPid > 0 && foregroundPid() == static_cast<DWORD>(hostPid);
    layout();
}
extern "C" void PacerAfterCollapse() {
    if (testing || !bar) return;
    expanded = false;
    layout();
}
extern "C" void PacerSyncOrder() {
    if (testing || !bar) return;
    const bool hostVisible = fixtureMode || !targetFrame.empty();
    const bool wantVisible = expanded || (!(prefs & 16) && ((prefs & 8) || hostVisible));
    syncOrder(wantVisible);
}
extern "C" void PacerCapsuleSetTheme(int t) {
    theme = t;
    if (persist) put(settings, L"Theme", t);
    applyPanelDwmTheme();
    if (bar) InvalidateRect(bar, nullptr, FALSE);
}
extern "C" int PacerCapsuleLang() { return lang; }
extern "C" void PacerCapsuleSetLang(int l) {
    lang = l;
    if (persist) put(settings, L"Lang", l);
    if (bar) InvalidateRect(bar, nullptr, FALSE);
}
extern "C" void PacerSetEditing(int v) {
    editing = v != 0;
    if (bar) InvalidateRect(bar, nullptr, FALSE);
}
extern "C" int PacerGaugeTest() {
    wchar_t text[128];
    summary(text, 128);
    return testing && IsWindow(bar) && gauge.ready && wcsstr(text, L"5h");
}
extern "C" int PacerCheckClickAdd() {
    if (!testing || !bar || !PacerAddEnabled()) return 0;
    RECT r;
    if (!GetClientRect(bar, &r)) return 0;
    SendMessageW(bar, WM_LBUTTONDOWN, MK_LBUTTON, MAKELPARAM(r.right - px(24), px(18)));
    return 1;
}
extern "C" void PacerStartClock(void (*callback)()) { clockChanged = callback; }
extern "C" int PacerConfirmQuit() {
    return MessageBoxW(panel, lang ? L"Scheduled work will pause. Quit?" : L"退出后定时任务将暂停。确认退出？",
        L"Codex Pacer", MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) == IDYES;
}
// Demo notification routing deliberately falls back to the Pacer panel.
extern "C" void PacerNotificationAccess(int, void (*status)(int)) { status(2); }
extern "C" void PacerPostGuardNotice(void (*failed)(int)) { failed(2); }
static HANDLE request;
extern "C" uint32_t PacerHoldIdle() {
    REASON_CONTEXT reason{};
    reason.Version = POWER_REQUEST_CONTEXT_VERSION;
    reason.Flags = POWER_REQUEST_CONTEXT_SIMPLE_STRING;
    reason.Reason.SimpleReasonString = const_cast<wchar_t*>(L"Codex Pacer: scheduled work");
    request = PowerCreateRequest(&reason);
    if (request == INVALID_HANDLE_VALUE) return 0;
    if (PowerSetRequest(request, PowerRequestSystemRequired)) return 1;
    CloseHandle(request);
    return 0;
}
extern "C" void PacerReleaseIdle(uint32_t) {
    PowerClearRequest(request, PowerRequestSystemRequired);
    CloseHandle(request);
}
extern "C" int PacerIdleEnabled(int fixture) {
    return get(appKey, fixture ? L"DemoIdle" : L"Idle", 1) != 0;
}
extern "C" void PacerSaveIdle(int fixture, int on) {
    put(appKey, fixture ? L"DemoIdle" : L"Idle", on);
}
