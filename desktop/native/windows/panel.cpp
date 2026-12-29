// Win32 peer of capsule.rs. Only the UI thread owns HWNDs, hooks and tray state.
// Worker updates carry aggregate numbers or a verified host PID, never text,
// accounts or thread IDs.
#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <algorithm>
using std::max;
using std::min;
#include <windows.h>
#include <windowsx.h>
#include <commctrl.h>
#include <dwmapi.h>
#include <objidl.h>
#include <gdiplus.h>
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

struct ThemePalette {
    COLORREF bg;
    COLORREF bgExpanded;
    COLORREF border;
    COLORREF ink;
    COLORREF muted;
    COLORREF accent;
    COLORREF low;
    COLORREF crit;
    COLORREF okStatus;
    bool light;
    float borderWidth;
};

static ThemePalette paletteFor(int t) {
    switch (t) {
    case 1: // Paper Bot
        return {RGB(250, 248, 245), RGB(250, 248, 245), RGB(229, 225, 216),
                RGB(24, 24, 27), RGB(113, 113, 122), RGB(31, 31, 31),
                RGB(180, 83, 9), RGB(185, 28, 28), RGB(31, 31, 31), true, 1.0f};
    case 2: // Sage Cat
        return {RGB(255, 255, 255), RGB(255, 255, 255), RGB(226, 232, 240),
                RGB(15, 23, 42), RGB(100, 116, 139), RGB(91, 122, 94),
                RGB(180, 83, 9), RGB(185, 28, 28), RGB(91, 122, 94), true, 1.0f};
    case 3: // 1-Bit Duck
        return {RGB(243, 241, 235), RGB(243, 241, 235), RGB(28, 28, 28),
                RGB(28, 28, 28), RGB(87, 83, 78), RGB(217, 155, 38),
                RGB(180, 83, 9), RGB(185, 28, 28), RGB(217, 155, 38), true, 1.5f};
    case 4: // Kaomoji CLI
        return {RGB(18, 20, 23), RGB(18, 20, 23), RGB(38, 42, 48),
                RGB(243, 244, 246), RGB(139, 148, 158), RGB(52, 211, 153),
                RGB(251, 191, 36), RGB(248, 113, 113), RGB(52, 211, 153), false, 1.0f};
    case 5: // Cobalt Ghost
        return {RGB(15, 20, 31), RGB(15, 20, 31), RGB(30, 41, 59),
                RGB(248, 250, 252), RGB(148, 163, 184), RGB(59, 107, 255),
                RGB(251, 191, 36), RGB(248, 113, 113), RGB(34, 197, 94), false, 1.0f};
    default: // Pixel Monster
        return {RGB(20, 20, 20), RGB(24, 24, 24), RGB(42, 42, 42),
                RGB(244, 244, 245), RGB(161, 161, 170), RGB(224, 108, 71),
                RGB(224, 108, 71), RGB(248, 113, 113), RGB(34, 197, 94), false, 1.0f};
    }
}

static Gdiplus::Color gcol(COLORREF c, BYTE alpha = 255) {
    return Gdiplus::Color(alpha, GetRValue(c), GetGValue(c), GetBValue(c));
}
static COLORREF pctColor(double v, const ThemePalette& p) {
    if (!std::isfinite(v) || v < 0.0) return p.muted;
    if (v <= 10.0) return p.crit;
    if (v <= 20.0) return p.low;
    return p.ink;
}
static COLORREF statusColor(double minVal, bool guard, bool attention, const ThemePalette& p) {
    if (attention || minVal == 0.0 || (minVal > 0.0 && minVal <= 10.0)) return p.crit;
    if (guard || (minVal > 10.0 && minVal <= 20.0)) return p.low;
    return p.okStatus;
}

static HWND panel, bar;
static bool barLayered = false;
static void renderBar(const Rect* explicitFrame = nullptr);
static NOTIFYICONDATAW tray{};
static UINT restart;
static void (*navigate)(int);
static void (*clockChanged)();
static Gauge pending{}, gauge{};
static SRWLOCK gaugeLock = SRWLOCK_INIT;
static ULONG_PTR gdipToken = 0;

static const UINT refresh = WM_APP + 10;
static const UINT trayClick = WM_APP + 11;
static const UINT hostChangedMsg = WM_APP + 12;
static const UINT_PTR timerIdlePoll = 1;
static const UINT_PTR timerHostPoll = 2;
static const UINT_PTR timerIdleMorph = 3;
static const UINT_PTR timerFade = 4;
static const UINT_PTR timerExpandAnim = 5;
static const UINT_PTR panelSubclassId = 100;

static bool testing, fixtureMode, persist, editing, trayAdded;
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

// Docking, dropdown, resize & drag state.
static Anchor anchor{1, 0.5, 0, 0};
static bool pendingDockRebase = false;
static bool hasDetachedPos = false;
static int detachedX = 0;
static int detachedY = 0;
static int customWidth = 416;   // 96-DPI logical pixels (matches macOS default)
static int customHeight = 560;  // 96-DPI logical pixels
static bool expanded = false;
static bool expandedUp = false;
static bool inLayout = false;
static bool panelSubclassed = false;
static pacer_dock::DropdownFocus dropdownFocus;
static int lastRgnW = 0;
static int lastRgnH = 0;
static int lastRgnR = 0;
static bool lastRgnEllipse = false;
static bool dragging = false;
static bool dragMoved = false;
static int dragSnapEdge = 0;
static POINT dragDownScreen{};
static Rect dragStartRect{};
static Rect dragStartPanelRect{};

// Idle dual-ring capsule & morph state.
static bool idleMinimized = false;
static bool idleMiniUp = false;
static bool idleMorphing = false;
static double idleBlend = 0.0;      // 0 = full bar, 1 = circular dual-ring
static double idleFromBlend = 0.0;
static double idleToBlend = 0.0;
static Rect restingBarRect{};
static Rect idleFromFrame{};
static Rect idleToFrame{};
static Rect idleHoverGrace{};
static ULONGLONG idleMorphStart = 0;
static ULONGLONG idleMorphDuration = 200;
static bool trackingMouse = false;
static int idleMenuDepth = 0;
static const int idleDiameterLogical = 54;

// Smooth visibility fade animation state (used when Codex restores/minimizes).
static double fadeAlpha = 1.0;
static double fadeFrom = 1.0;
static double fadeTo = 1.0;
static ULONGLONG fadeStart = 0;
static ULONGLONG fadeDuration = 180;
static bool fading = false;
static bool logicalVisible = false;
static Rect fadeBaseFrame{};

// Expand/collapse animation state (bar glide + panel curtain reveal & alpha).
static bool expandAnimating = false;
static double expandProgress = 0.0;     // 0 = collapsed, 1 = expanded
static double expandFrom = 0.0;
static double expandTo = 0.0;
static ULONGLONG expandStart = 0;
static ULONGLONG expandDuration = 200;
static Rect expandBarFrom{};
static Rect expandBarTo{};
static Rect expandPanelTarget{};
static bool expandHiding = false;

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
    put(settings, L"CustomWidth", static_cast<DWORD>(pacer_dock::clampCustomWidth(customWidth)));
    put(settings, L"CustomHeight", static_cast<DWORD>(pacer_dock::clampCustomHeight(customHeight)));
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
    customWidth = pacer_dock::clampCustomWidth(static_cast<int>(get(settings, L"CustomWidth", 416)));
    customHeight = pacer_dock::clampCustomHeight(static_cast<int>(get(settings, L"CustomHeight", 560)));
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

static int barCornerRadiusLogical() {
    if (expanded) {
        if (theme == 0 || theme == 4) return 10;
        if (theme == 3) return 8;
        return 12;
    }
    if ((prefs & 3) == 2 && gauge.ready) return theme == 3 ? 8 : 12;
    if (theme == 0 || theme == 4) return 8;
    if (theme == 3) return 6;
    return 20;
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

static void applyPanelDwmTheme() {
    if (!panel || testing) return;
    const ThemePalette pal = paletteFor(theme);
    const BOOL darkMode = pal.light ? FALSE : TRUE;
    DwmSetWindowAttribute(panel, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &darkMode, sizeof(darkMode));
    const COLORREF border = pal.border;
    DwmSetWindowAttribute(panel, 34 /* DWMWA_BORDER_COLOR */, &border, sizeof(border));
    RedrawWindow(panel, nullptr, nullptr, RDW_FRAME | RDW_INVALIDATE);
}

static void paintPanelRim(HWND hwnd) {
    RECT wr{};
    if (!GetWindowRect(hwnd, &wr)) return;
    const int w = wr.right - wr.left;
    const int h = wr.bottom - wr.top;
    if (w <= 0 || h <= 0) return;
    HDC dc = GetWindowDC(hwnd);
    if (!dc) return;
    const unsigned dpi = dpiFor(hwnd);
    const int rim = px(5, dpi);
    const ThemePalette pal = paletteFor(theme);
    HBRUSH bg = CreateSolidBrush(pal.bgExpanded);
    if (!expandedUp) {
        RECT left{0, 0, rim, h};
        RECT right{w - rim, 0, w, h};
        RECT bot{0, h - rim, w, h};
        FillRect(dc, &left, bg);
        FillRect(dc, &right, bg);
        FillRect(dc, &bot, bg);
    } else {
        RECT left{0, 0, rim, h};
        RECT right{w - rim, 0, w, h};
        RECT top{0, 0, w, rim};
        FillRect(dc, &left, bg);
        FillRect(dc, &right, bg);
        FillRect(dc, &top, bg);
    }
    DeleteObject(bg);

    HPEN borderPen = CreatePen(PS_SOLID, 1, pal.border);
    auto oldPen = SelectObject(dc, borderPen);
    auto oldBrush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    Rectangle(dc, 0, 0, w, h);
    SelectObject(dc, oldPen);
    DeleteObject(borderPen);

    // Subtle diagonal resize grip indicator at the outer bottom-right / top-right corner.
    HPEN gripPen = CreatePen(PS_SOLID, 1, pal.muted);
    oldPen = SelectObject(dc, gripPen);
    const int g = px(4, dpi);
    if (!expandedUp) {
        MoveToEx(dc, w - rim - g, h - 2, nullptr);
        LineTo(dc, w - 2, h - rim - g);
        MoveToEx(dc, w - rim, h - 2, nullptr);
        LineTo(dc, w - 2, h - rim);
    } else {
        MoveToEx(dc, w - rim - g, 1, nullptr);
        LineTo(dc, w - 2, rim + g - 1);
        MoveToEx(dc, w - rim, 1, nullptr);
        LineTo(dc, w - 2, rim - 1);
    }
    SelectObject(dc, oldPen);
    SelectObject(dc, oldBrush);
    DeleteObject(gripPen);
    ReleaseDC(hwnd, dc);
}

static LRESULT CALLBACK panelSubclassProc(
    HWND hwnd,
    UINT msg,
    WPARAM wp,
    LPARAM lp,
    UINT_PTR /*uIdSubclass*/,
    DWORD_PTR /*dwRefData*/
) {
    switch (msg) {
    case WM_NCCALCSIZE:
        if (wp == TRUE && lp != 0) {
            auto* ncp = reinterpret_cast<NCCALCSIZE_PARAMS*>(lp);
            RECT& rc = ncp->rgrc[0];
            const int rim = px(5, dpiFor(hwnd));
            if (rc.right - rc.left > rim * 2 && rc.bottom - rc.top > rim) {
                rc.left += rim;
                rc.right -= rim;
                if (expandedUp) rc.top += rim;
                else rc.bottom -= rim;
            }
            return 0;
        }
        break;
    case WM_NCPAINT:
        paintPanelRim(hwnd);
        return 0;
    case WM_NCHITTEST: {
        const LRESULT def = DefSubclassProc(hwnd, msg, wp, lp);
        if (def != HTCLIENT && def != HTNOWHERE) return def;
        const Rect wr = windowRect(hwnd);
        if (wr.empty()) return def;
        const unsigned dpi = dpiFor(hwnd);
        const int edge = px(6, dpi);
        const int corner = px(16, dpi);
        const int sx = GET_X_LPARAM(lp);
        const int sy = GET_Y_LPARAM(lp);
        const bool onLeft = sx >= wr.left && sx < wr.left + edge;
        const bool onRight = sx <= wr.right && sx > wr.right - edge;
        const bool onBottom = !expandedUp && sy <= wr.bottom && sy > wr.bottom - edge;
        const bool onTop = expandedUp && sy >= wr.top && sy < wr.top + edge;
        const bool nearLeft = sx >= wr.left && sx < wr.left + corner;
        const bool nearRight = sx <= wr.right && sx > wr.right - corner;
        if (onBottom && nearRight) return HTBOTTOMRIGHT;
        if (onBottom && nearLeft) return HTBOTTOMLEFT;
        if (onTop && nearRight) return HTTOPRIGHT;
        if (onTop && nearLeft) return HTTOPLEFT;
        if (onBottom) return HTBOTTOM;
        if (onTop) return HTTOP;
        if (onRight) return HTRIGHT;
        if (onLeft) return HTLEFT;
        return def;
    }
    case WM_GETMINMAXINFO: {
        auto* mmi = reinterpret_cast<MINMAXINFO*>(lp);
        const unsigned dpi = dpiFor(hwnd);
        mmi->ptMinTrackSize.x = px(360, dpi);
        mmi->ptMinTrackSize.y = px(340, dpi);
        mmi->ptMaxTrackSize.x = px(960, dpi);
        return 0;
    }
    case WM_SIZE: {
        const LRESULT res = DefSubclassProc(hwnd, msg, wp, lp);
        if (!inLayout && expanded && !testing && bar && wp == SIZE_RESTORED && IsWindowVisible(hwnd)) {
            const Rect pr = windowRect(hwnd);
            const Rect br = windowRect(bar);
            if (!pr.empty() && !br.empty()) {
                const unsigned dpi = dpiFor(hwnd);
                const int gap = px(4, dpi);
                const int barH = br.height();
                const int barTop = expandedUp ? (pr.bottom + gap) : (pr.top - gap - barH);
                customWidth = pacer_dock::clampCustomWidth(pacer_dock::toLogical(pr.width(), dpi));
                customHeight = pacer_dock::clampCustomHeight(pacer_dock::toLogical(pr.height(), dpi));
                inLayout = true;
                if (barLayered) {
                    const Rect nextBar{pr.left, barTop, pr.left + pr.width(), barTop + barH};
                    renderBar(&nextBar);
                } else {
                    SetWindowPos(bar, nullptr, pr.left, barTop, pr.width(), barH,
                        SWP_NOZORDER | SWP_NOACTIVATE);
                    const int rad = px(barCornerRadiusLogical() * 2, dpi);
                    lastRgnW = 0; // force refresh
                    lastRgnEllipse = false;
                    SetWindowRgn(bar, CreateRoundRectRgn(0, 0, pr.width() + 1, barH + 1, rad, rad), TRUE);
                    lastRgnW = pr.width();
                    lastRgnH = barH;
                    lastRgnR = rad;
                    InvalidateRect(bar, nullptr, FALSE);
                }
                inLayout = false;
            }
        }
        return res;
    }
    case WM_EXITSIZEMOVE: {
        const LRESULT res = DefSubclassProc(hwnd, msg, wp, lp);
        if (expanded && !testing && bar) {
            const Rect pr = windowRect(hwnd);
            const Rect br = windowRect(bar);
            const unsigned dpi = dpiFor(hwnd);
            if (!pr.empty()) {
                customWidth = pacer_dock::clampCustomWidth(pacer_dock::toLogical(pr.width(), dpi));
                customHeight = pacer_dock::clampCustomHeight(pacer_dock::toLogical(pr.height(), dpi));
            }
            if (!(prefs & 64) && !br.empty()) {
                const Rect hostWork = currentHostWork();
                if (!hostWork.empty()) {
                    anchor = pacer_dock::anchorForBar(hostWork, br, anchor.edge ? anchor.edge : 1, dpi);
                }
            } else if (!br.empty()) {
                detachedX = br.left;
                detachedY = br.top;
                hasDetachedPos = true;
            }
            saveDockState();
        }
        return res;
    }
    case WM_NCDESTROY:
        RemoveWindowSubclass(hwnd, panelSubclassProc, panelSubclassId);
        panelSubclassed = false;
        break;
    }
    return DefSubclassProc(hwnd, msg, wp, lp);
}

static void styleDropdownPanel() {
    if (!panel || testing) return;
    LONG_PTR style = GetWindowLongPtrW(panel, GWL_STYLE);
    style &= ~(WS_CAPTION | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU | WS_BORDER);
    style |= WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN | WS_CLIPSIBLINGS;
    SetWindowLongPtrW(panel, GWL_STYLE, style);
    LONG_PTR ex = GetWindowLongPtrW(panel, GWL_EXSTYLE);
    ex |= WS_EX_TOOLWINDOW | WS_EX_LAYERED;
    ex &= ~WS_EX_APPWINDOW;
    SetWindowLongPtrW(panel, GWL_EXSTYLE, ex);
    SetLayeredWindowAttributes(panel, 0, 255, LWA_ALPHA);
    const DWORD cornerRound = 2; // DWMWCP_ROUND
    DwmSetWindowAttribute(panel, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &cornerRound, sizeof(cornerRound));
    applyPanelDwmTheme();
    if (!panelSubclassed) {
        panelSubclassed = SetWindowSubclass(panel, panelSubclassProc, panelSubclassId, 0) != FALSE;
    }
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

static void invalidateBar() {
    if (!bar) return;
    if (barLayered) renderBar(nullptr);
    else InvalidateRect(bar, nullptr, FALSE);
}

static void updateBarRegion(int w, int h, int radius, bool ellipse) {
    if (barLayered) {
        // Per-pixel alpha layered windows need no jagged GDI HRGN mask.
        if (lastRgnW != 0 || lastRgnH != 0 || lastRgnEllipse) {
            SetWindowRgn(bar, nullptr, TRUE);
            lastRgnW = lastRgnH = lastRgnR = 0;
            lastRgnEllipse = false;
        }
        return;
    }
    if (w == lastRgnW && h == lastRgnH && radius == lastRgnR && ellipse == lastRgnEllipse) return;
    lastRgnW = w;
    lastRgnH = h;
    lastRgnR = radius;
    lastRgnEllipse = ellipse;
    HRGN rgn = ellipse
        ? CreateEllipticRgn(0, 0, w + 1, h + 1)
        : CreateRoundRectRgn(0, 0, w + 1, h + 1, radius, radius);
    SetWindowRgn(bar, rgn, TRUE);
}

static RECT plusHitRect(const RECT& r, unsigned dpi) {
    // Matches macOS layout: plus sits at [w-70, w-34], chevron at [w-34, w].
    return RECT{r.right - px(70, dpi), 0, r.right - px(34, dpi), r.bottom};
}

extern "C" int PacerCanHide() {
    return testing || trayAdded || (bar && !(prefs & 16));
}
extern "C" int PacerAddEnabled() { return gauge.ready && !editing && !gauge.stale; }

static void stopIdleMorph() {
    if (bar) KillTimer(bar, timerIdleMorph);
    idleMorphing = false;
}

static Rect computeRestingBar(unsigned dpi, Rect* outHostWork, Rect* outScreenWork, bool* outRebased) {
    // Match macOS bar widths so standard/detailed mode never jumps on expand.
    const int compactW = px((prefs & 3) == 0 ? 296 : 416, dpi);
    const int barH = px((prefs & 3) == 2 && gauge.ready ? 64 : 42, dpi);
    const Rect current = (idleMinimized || idleMorphing) && !restingBarRect.empty()
        ? restingBarRect
        : windowRect(bar);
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
        if (current.empty()) {
            const Rect work = monitorWorkForRect(Rect{0, 0, 1, 1});
            baseBar = Rect{work.right - compactW - px(16, dpi), work.top + px(16, dpi),
                           work.right - px(16, dpi), work.top + px(16, dpi) + barH};
        }
        screenWork = monitorWorkForRect(baseBar);
        baseBar = pacer_dock::constrainRect(baseBar, screenWork);
    }
    if (outHostWork) *outHostWork = hostWork;
    if (outScreenWork) *outScreenWork = screenWork;
    if (outRebased) *outRebased = rebased;
    return baseBar;
}

static bool idleEligible() {
    return (prefs & 128) != 0 && bar && IsWindowVisible(bar) && !testing && !(prefs & 16) &&
        gauge.ready && !expanded && !dragging && idleMenuDepth == 0 &&
        (fixtureMode || (prefs & 8) || !targetFrame.empty());
}

static void applyMorphFrame(ULONGLONG now) {
    if (!idleMorphing || !bar) return;
    const double raw = idleMorphDuration > 0
        ? static_cast<double>(now - idleMorphStart) / static_cast<double>(idleMorphDuration)
        : 1.0;
    const double fraction = pacer_dock::unit(raw);
    const double eased = pacer_dock::softStep(fraction);
    const Rect frame = fraction >= 1.0 ? idleToFrame : pacer_dock::mixRect(idleFromFrame, idleToFrame, eased);
    idleBlend = fraction >= 1.0 ? idleToBlend : (idleFromBlend + (idleToBlend - idleFromBlend) * eased);
    const unsigned dpi = activeBarDpi();
    const int baseRad = px(barCornerRadiusLogical(), dpi);
    const int minDim = std::min(frame.width(), frame.height());
    const int rPx = static_cast<int>(std::llround(baseRad * (1.0 - idleBlend) + (minDim / 2.0) * idleBlend));
    inLayout = true;
    if (barLayered) {
        renderBar(&frame);
    } else {
        SetWindowPos(bar, nullptr, frame.left, frame.top, frame.width(), frame.height(),
            SWP_NOZORDER | SWP_NOACTIVATE);
        updateBarRegion(frame.width(), frame.height(), rPx * 2, fraction >= 1.0 && idleMinimized);
        InvalidateRect(bar, nullptr, FALSE);
        UpdateWindow(bar);
    }
    inLayout = false;
    if (fraction >= 1.0) {
        stopIdleMorph();
        idleBlend = idleToBlend;
    }
}

static void setIdleMinimized(bool wantMini, bool animate) {
    if (!bar) return;
    const double targetBlend = wantMini ? 1.0 : 0.0;
    if (idleMinimized == wantMini && !idleMorphing) return;
    // Do not restart an in-flight morph targeting the same state.
    if (animate && idleMorphing && idleMinimized == wantMini && idleToBlend == targetBlend) return;
    if (wantMini && !idleEligible()) return;
    const unsigned dpi = activeBarDpi();
    Rect hostWork{}, screenWork{};
    const Rect rest = computeRestingBar(dpi, &hostWork, &screenWork, nullptr);
    restingBarRect = rest;
    if (wantMini && !idleMorphing) {
        idleMiniUp = (anchor.edge == 3) ||
            (!anchor.edge && pacer_dock::pickVerticalEdge(rest, hostWork, screenWork) == 3);
    }
    const int d = px(idleDiameterLogical, dpi);
    const Rect ringFrame = pacer_dock::miniFrameForBar(rest, screenWork, d, idleMiniUp);
    idleHoverGrace = wantMini ? Rect{} : ringFrame;
    idleMinimized = wantMini;
    const Rect target = wantMini ? ringFrame : rest;

    if (!animate || testing || !IsWindowVisible(bar)) {
        stopIdleMorph();
        idleBlend = targetBlend;
        inLayout = true;
        if (barLayered) {
            renderBar(&target);
        } else {
            SetWindowPos(bar, nullptr, target.left, target.top, target.width(), target.height(),
                SWP_NOZORDER | SWP_NOACTIVATE);
            updateBarRegion(target.width(), target.height(),
                wantMini ? d : px(barCornerRadiusLogical() * 2, dpi), wantMini);
            InvalidateRect(bar, nullptr, FALSE);
        }
        inLayout = false;
        return;
    }

    idleFromFrame = windowRect(bar);
    idleToFrame = target;
    idleFromBlend = idleBlend;
    idleToBlend = targetBlend;
    idleMorphStart = GetTickCount64();
    const double travel = std::max(std::abs(idleToBlend - idleFromBlend),
        std::min(1.0, std::abs(target.width() - idleFromFrame.width()) / 260.0));
    idleMorphDuration = static_cast<ULONGLONG>(std::max(80.0, 200.0 * travel));
    idleMorphing = true;
    SetTimer(bar, timerIdleMorph, 16, nullptr);
    applyMorphFrame(idleMorphStart);
}

static void advanceFade(ULONGLONG now) {
    if (!fading || !bar) return;
    const double raw = fadeDuration > 0
        ? static_cast<double>(now - fadeStart) / static_cast<double>(fadeDuration)
        : 1.0;
    const double t = pacer_dock::unit(raw);
    const bool showing = fadeTo > fadeFrom;
    const double eased = showing ? (1.0 - std::pow(1.0 - t, 3.0)) : (t * t);
    fadeAlpha = pacer_dock::unit(fadeFrom + (fadeTo - fadeFrom) * eased);

    Rect drawFrame = fadeBaseFrame.empty() ? windowRect(bar) : fadeBaseFrame;
    if (showing && !expanded && !idleMinimized && !idleMorphing && !drawFrame.empty()) {
        const int maxShift = px(5, activeBarDpi());
        const int offset = static_cast<int>(std::llround((1.0 - eased) * static_cast<double>(maxShift)));
        const int dy = (anchor.edge == 3) ? offset : -offset;
        drawFrame.top += dy;
        drawFrame.bottom += dy;
    }
    if (barLayered) renderBar(&drawFrame);

    if (t >= 1.0) {
        KillTimer(bar, timerFade);
        fading = false;
        fadeAlpha = fadeTo;
        if (fadeTo <= 0.0) {
            ShowWindow(bar, SW_HIDE);
        } else if (barLayered && !fadeBaseFrame.empty()) {
            renderBar(&fadeBaseFrame);
        }
    }
}

static void applyVisibilityTransition(bool wantVisible, const Rect& targetBar, HWND zOrder, UINT baseFlags) {
    if (!bar) return;
    if (testing || !barLayered) {
        KillTimer(bar, timerFade);
        fading = false;
        fadeAlpha = wantVisible ? 1.0 : 0.0;
        logicalVisible = wantVisible;
        SetWindowPos(bar, zOrder, targetBar.left, targetBar.top,
            targetBar.width(), targetBar.height(),
            baseFlags | (wantVisible ? SWP_SHOWWINDOW : SWP_HIDEWINDOW));
        if (barLayered && wantVisible) renderBar(&targetBar);
        return;
    }

    if (wantVisible) {
        const bool alreadyVisible = IsWindowVisible(bar) != 0;
        const bool needFadeIn = !logicalVisible || !alreadyVisible;
        logicalVisible = true;
        fadeBaseFrame = targetBar;
        if (needFadeIn) {
            fadeFrom = alreadyVisible ? fadeAlpha : 0.0;
            fadeTo = 1.0;
            fadeAlpha = fadeFrom;
            fadeStart = GetTickCount64();
            fadeDuration = 180;
            fading = true;
            // Render at starting alpha BEFORE showing so there is never an opaque flash.
            Rect initial = targetBar;
            if (!expanded && !idleMinimized && !idleMorphing) {
                const int maxShift = px(5, activeBarDpi());
                const int dy = (anchor.edge == 3) ? maxShift : -maxShift;
                initial.top += dy;
                initial.bottom += dy;
            }
            SetWindowPos(bar, zOrder, initial.left, initial.top,
                initial.width(), initial.height(),
                baseFlags | SWP_SHOWWINDOW);
            renderBar(&initial);
            SetTimer(bar, timerFade, 16, nullptr);
            return;
        }
        SetWindowPos(bar, zOrder, targetBar.left, targetBar.top,
            targetBar.width(), targetBar.height(), baseFlags);
        if (!fading) {
            fadeAlpha = 1.0;
            renderBar(&targetBar);
        }
    } else {
        if (!logicalVisible && IsWindowVisible(bar) == 0) return;
        logicalVisible = false;
        if (IsWindowVisible(bar) == 0) {
            KillTimer(bar, timerFade);
            fading = false;
            fadeAlpha = 0.0;
            return;
        }
        if (!fading || fadeTo > 0.0) {
            fadeBaseFrame = windowRect(bar);
            fadeFrom = fadeAlpha;
            fadeTo = 0.0;
            fadeStart = GetTickCount64();
            fadeDuration = 150;
            fading = true;
            SetTimer(bar, timerFade, 16, nullptr);
        }
    }
}

static void resetPanelAnimSurface() {
    if (!panel || testing) return;
    SetWindowRgn(panel, nullptr, TRUE);
    SetLayeredWindowAttributes(panel, 0, 255, LWA_ALPHA);
}

static void applyExpandFrame(double progress) {
    const double eased = (expandTo > expandFrom)
        ? (1.0 - std::pow(1.0 - progress, 3.0))
        : (progress * progress * (3.0 - 2.0 * progress));
    const double p = pacer_dock::unit(expandFrom + (expandTo - expandFrom) * eased);
    expandProgress = p;

    // 1. Smoothly glide/resize the floating bar in lockstep.
    if (bar && !expandBarFrom.empty() && !expandBarTo.empty()) {
        const Rect curBar = expandBarFrom.same(expandBarTo)
            ? expandBarTo
            : pacer_dock::mixRect(expandBarFrom, expandBarTo, eased);
        fadeBaseFrame = curBar;
        if (barLayered) {
            renderBar(&curBar);
        } else {
            SetWindowPos(bar, nullptr, curBar.left, curBar.top, curBar.width(), curBar.height(),
                SWP_NOZORDER | SWP_NOACTIVATE);
            updateBarRegion(curBar.width(), curBar.height(), px(barCornerRadiusLogical() * 2), false);
        }
    }

    // 2. Smoothly reveal/hide the dropdown panel via clipped height + DWM alpha (zero WebView2 reflow).
    if (panel && !testing && !expandPanelTarget.empty()) {
        const int pw = expandPanelTarget.width();
        const int ph = expandPanelTarget.height();
        const int visH = std::max(1, static_cast<int>(std::llround(static_cast<double>(ph) * p)));
        const int rad = px(12, dpiFor(panel));
        HRGN clip = expandedUp
            ? CreateRoundRectRgn(0, ph - visH, pw + 1, ph + 1, rad, rad)
            : CreateRoundRectRgn(0, 0, pw + 1, visH + 1, rad, rad);
        SetWindowRgn(panel, clip, TRUE);
        const BYTE alpha = static_cast<BYTE>(std::llround(255.0 * p));
        SetLayeredWindowAttributes(panel, 0, alpha, LWA_ALPHA);
    }
}

static void advanceExpandAnim(ULONGLONG now) {
    if (!expandAnimating) return;
    const double raw = expandDuration > 0
        ? static_cast<double>(now - expandStart) / static_cast<double>(expandDuration)
        : 1.0;
    const double t = pacer_dock::unit(raw);
    applyExpandFrame(t);

    if (t >= 1.0) {
        if (bar) KillTimer(bar, timerExpandAnim);
        expandAnimating = false;
        expandProgress = expandTo;
        if (expandTo >= 1.0) {
            resetPanelAnimSurface();
            if (bar && !expandBarTo.empty() && barLayered) {
                fadeBaseFrame = expandBarTo;
                renderBar(&expandBarTo);
            }
            expandHiding = false;
        } else {
            // Animation finished collapsing: notify Rust to invoke Tao's window.hide().
            const bool shouldHide = expandHiding;
            expandHiding = false;
            if (shouldHide && navigate) {
                navigate(8);
            } else {
                resetPanelAnimSurface();
            }
        }
    }
}

static void startExpandAnim(bool show, const Rect& fromBar, const Rect& toBar, const Rect& targetPanel) {
    if (!bar) return;
    if (testing || !panel) {
        KillTimer(bar, timerExpandAnim);
        expandAnimating = false;
        expandProgress = show ? 1.0 : 0.0;
        expandHiding = false;
        return;
    }
    expandBarFrom = fromBar.empty() ? toBar : fromBar;
    expandBarTo = toBar;
    expandPanelTarget = targetPanel.empty() ? windowRect(panel) : targetPanel;
    expandFrom = expandAnimating ? expandProgress : (show ? 0.0 : 1.0);
    expandTo = show ? 1.0 : 0.0;
    expandHiding = !show;
    const double span = std::max(0.25, std::abs(expandTo - expandFrom));
    expandDuration = static_cast<ULONGLONG>(std::llround((show ? 210.0 : 170.0) * span));
    expandStart = GetTickCount64();
    expandAnimating = true;
    applyExpandFrame(0.0);
    SetTimer(bar, timerExpandAnim, 16, nullptr);
}

static void layout() {
    if (!bar || inLayout) return;
    inLayout = true;
    const bool hostVisible = fixtureMode || !targetFrame.empty();
    const bool wantVisible = !testing && ((expanded && panel != nullptr) || (!(prefs & 16) && ((prefs & 8) || hostVisible)));
    const unsigned dpi = activeBarDpi();
    const bool docked = !(prefs & 64) && anchor.edge != 0;

    Rect hostWork{}, screenWork{};
    bool rebased = false;
    const Rect baseBar = computeRestingBar(dpi, &hostWork, &screenWork, &rebased);

    if ((idleMinimized || idleMorphing) && (!idleEligible() || !wantVisible || expanded)) {
        stopIdleMorph();
        idleMinimized = false;
        idleBlend = 0.0;
        idleHoverGrace = Rect{};
    }

    if (!idleMinimized && !idleMorphing) {
        restingBarRect = baseBar;
    }

    Rect targetBar = baseBar;
    Rect targetPanel{};
    const bool showDropdown = expanded && !testing && panel != nullptr;
    if (showDropdown) {
        const int expandW = px(pacer_dock::clampCustomWidth(customWidth), dpi);
        const int expandH = px(pacer_dock::clampCustomHeight(customHeight), dpi);
        const int minPanelH = px(340, dpi);
        const int gap = px(4, dpi);
        Rect seed = baseBar;
        if (docked && !hostWork.empty() && anchor.ratio > 0.3 && anchor.ratio < 0.7) {
            const int cx = baseBar.midX();
            seed = Rect{cx - expandW / 2, baseBar.top, cx + expandW / 2, baseBar.bottom};
        }
        const ExpandedLayout ex = pacer_dock::computeExpandedLayout(
            seed, expandW, expandH, minPanelH, gap, hostWork, screenWork, docked ? anchor.edge : 0);
        targetBar = ex.bar;
        targetPanel = ex.panel;
        if (expandedUp != ex.expandUp) {
            expandedUp = ex.expandUp;
            if (panel) {
                SetWindowPos(panel, nullptr, 0, 0, 0, 0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    } else {
        expandedUp = (anchor.edge == 3);
        if (idleMinimized) {
            restingBarRect = baseBar;
            const int d = px(idleDiameterLogical, dpi);
            targetBar = pacer_dock::miniFrameForBar(baseBar, screenWork, d, idleMiniUp);
        }
    }

    const int w = targetBar.width();
    const int h = targetBar.height();
    const Rect current = windowRect(bar);
    const bool wantTopmost = shouldBeTopmost();
    const bool isCurrentlyTopmost = (GetWindowLongPtrW(bar, GWL_EXSTYLE) & WS_EX_TOPMOST) != 0;
    UINT flags = SWP_NOACTIVATE | (wantVisible ? SWP_SHOWWINDOW : SWP_HIDEWINDOW);
    HWND zOrder = wantTopmost ? HWND_TOPMOST : HWND_NOTOPMOST;
    if (!wantTopmost && !isCurrentlyTopmost && wantVisible && hostHwnd && !targetFrame.empty()) {
        flags |= SWP_NOZORDER;
    }
    const bool geometryChanged = !targetBar.same(current);
    const bool visibilityChanged = (logicalVisible != wantVisible) || (!fading && (IsWindowVisible(bar) != 0) != wantVisible);
    if (!idleMorphing && !expandAnimating && (geometryChanged || visibilityChanged || wantTopmost != isCurrentlyTopmost)) {
        if (visibilityChanged) {
            applyVisibilityTransition(wantVisible, targetBar, zOrder, flags);
        } else {
            fadeBaseFrame = targetBar;
            if (barLayered) {
                SetWindowPos(bar, zOrder, targetBar.left, targetBar.top, w, h, flags);
                renderBar(&targetBar);
            } else {
                SetWindowPos(bar, zOrder, targetBar.left, targetBar.top, w, h, flags);
                updateBarRegion(w, h,
                    idleMinimized ? h : px(barCornerRadiusLogical() * 2, dpi),
                    idleMinimized);
                InvalidateRect(bar, nullptr, FALSE);
            }
        }
    } else if (idleMorphing && visibilityChanged) {
        applyVisibilityTransition(wantVisible, targetBar, zOrder, flags | SWP_NOMOVE | SWP_NOSIZE);
    }
    if (showDropdown && !targetPanel.empty() && !expandAnimating) {
        const Rect curPanel = windowRect(panel);
        if (!targetPanel.same(curPanel)) {
            SetWindowPos(panel, nullptr, targetPanel.left, targetPanel.top,
                targetPanel.width(), targetPanel.height(),
                SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    inLayout = false;
    if (wantVisible) syncOrder(true);
    if (rebased) saveDockState();
}

static bool pointerOverCapsule() {
    POINT p{};
    if (!GetCursorPos(&p)) return false;
    const Rect br = windowRect(bar);
    if (p.x >= br.left && p.x < br.right && p.y >= br.top && p.y < br.bottom) {
        return WindowFromPoint(p) == bar;
    }
    if (!idleHoverGrace.empty() && idleHoverGrace.intersects(br) &&
        p.x >= idleHoverGrace.left && p.x < idleHoverGrace.right &&
        p.y >= idleHoverGrace.top && p.y < idleHoverGrace.bottom) {
        return true;
    }
    idleHoverGrace = Rect{};
    return false;
}

static void checkIdlePointer() {
    if (testing || !(prefs & 128)) return;
    if (!idleEligible()) {
        if (idleMinimized || idleMorphing) {
            setIdleMinimized(false, false);
        }
        return;
    }
    const bool busy = (GetAsyncKeyState(VK_LBUTTON) & 0x8000) != 0;
    if (busy) return;
    setIdleMinimized(!pointerOverCapsule(), true);
}

static void configureIdleTimer() {
    if (!bar) return;
    if ((prefs & 128) && !testing) {
        SetTimer(bar, timerIdlePoll, 80, nullptr);
    } else {
        KillTimer(bar, timerIdlePoll);
        if (idleMinimized || idleMorphing) setIdleMinimized(false, true);
    }
}

static void checkDropdownFocus(bool foregroundEvent, bool lostWindow) {
    const bool active = hostPid > 0 && foregroundPid() == static_cast<DWORD>(hostPid);
    if (dropdownFocus.update(active, foregroundEvent, lostWindow, (prefs & 8) != 0,
                             expanded, editing) && navigate) {
        navigate(6);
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

static int currentKaomojiMood() {
    if (!gauge.ready) return 0;
    const double minRem = std::min(gauge.five, gauge.week);
    const double maxUsed = (std::isfinite(minRem) && minRem >= 0.0) ? (100.0 - minRem) : 0.0;
    return maxUsed >= 90.0 ? 2 : maxUsed >= 70.0 ? 1 : 0;
}

static void addRoundedRect(Gdiplus::GraphicsPath& path, float x, float y, float w, float h, float r) {
    const float maxR = std::min(w, h) * 0.5f;
    const float rr = std::max(0.0f, std::min(r, maxR));
    if (rr <= 0.5f) {
        path.AddRectangle(Gdiplus::RectF(x, y, w, h));
        return;
    }
    const float d = rr * 2.0f;
    path.AddArc(x, y, d, d, 180.0f, 90.0f);
    path.AddArc(x + w - d, y, d, d, 270.0f, 90.0f);
    path.AddArc(x + w - d, y + h - d, d, d, 0.0f, 90.0f);
    path.AddArc(x, y + h - d, d, d, 90.0f, 90.0f);
    path.CloseFigure();
}

static void drawMascot(Gdiplus::Graphics& g, float ox, float oy, float boxW, float boxH, int th, BYTE alpha) {
    if (alpha == 0) return;
    if (th == 0) { // Pixel Monster (crisp unsmoothed pixel squares)
        static const uint16_t rows[8] = {
            0x0104, 0x0088, 0x01FC, 0x0376, 0x07FF, 0x05FD, 0x0505, 0x00D8
        };
        const auto oldSmooth = g.GetSmoothingMode();
        const auto oldOffset = g.GetPixelOffsetMode();
        g.SetSmoothingMode(Gdiplus::SmoothingModeNone);
        g.SetPixelOffsetMode(Gdiplus::PixelOffsetModeHalf);
        const float cell = std::max(1.0f, std::floor(std::min(boxW / 11.0f, boxH / 8.0f)));
        const float sx = std::floor(ox + (boxW - 11.0f * cell) * 0.5f);
        const float sy = std::floor(oy + (boxH - 8.0f * cell) * 0.5f);
        Gdiplus::SolidBrush body(Gdiplus::Color(alpha, 224, 108, 71));
        for (int r = 0; r < 8; ++r) {
            for (int c = 0; c < 11; ++c) {
                if ((rows[r] >> (10 - c)) & 1) {
                    g.FillRectangle(&body, sx + c * cell, sy + r * cell, cell, cell);
                }
            }
        }
        Gdiplus::SolidBrush eye(Gdiplus::Color(alpha, 255, 255, 255));
        g.FillRectangle(&eye, sx + 3 * cell, sy + 3 * cell, cell, cell);
        g.FillRectangle(&eye, sx + 7 * cell, sy + 3 * cell, cell, cell);
        g.SetSmoothingMode(oldSmooth);
        g.SetPixelOffsetMode(oldOffset);
    } else if (th == 1) { // Paper Bot
        const float s = std::min(boxW, boxH) / 18.0f;
        const float sx = ox + (boxW - 18.0f * s) * 0.5f;
        const float sy = oy + (boxH - 18.0f * s) * 0.5f;
        Gdiplus::Pen inkPen(Gdiplus::Color(alpha, 31, 31, 31), 1.4f * s);
        Gdiplus::SolidBrush inkBrush(Gdiplus::Color(alpha, 31, 31, 31));
        Gdiplus::SolidBrush headFill(Gdiplus::Color(alpha, 250, 248, 245));
        g.DrawLine(&inkPen, sx + 9 * s, sy + 1.5f * s, sx + 9 * s, sy + 4.5f * s);
        g.FillEllipse(&inkBrush, sx + 7.9f * s, sy + 0.4f * s, 2.2f * s, 2.2f * s);
        Gdiplus::GraphicsPath head;
        addRoundedRect(head, sx + 2.5f * s, sy + 4.5f * s, 13.0f * s, 11.0f * s, 3.0f * s);
        g.FillPath(&headFill, &head);
        g.DrawPath(&inkPen, &head);
        Gdiplus::GraphicsPath visor;
        addRoundedRect(visor, sx + 4.5f * s, sy + 6.9f * s, 9.0f * s, 6.2f * s, 1.5f * s);
        g.FillPath(&inkBrush, &visor);
        g.FillEllipse(&headFill, sx + 6.4f * s, sy + 8.8f * s, 1.8f * s, 1.8f * s);
        g.FillEllipse(&headFill, sx + 9.8f * s, sy + 8.8f * s, 1.8f * s, 1.8f * s);
    } else if (th == 2) { // Sage Cat (cute black cat face)
        const float s = std::min(boxW, boxH) / 22.0f;
        const float sx = ox + (boxW - 22.0f * s) * 0.5f;
        const float sy = oy + (boxH - 20.0f * s) * 0.5f;
        Gdiplus::SolidBrush catBrush(Gdiplus::Color(alpha, 17, 17, 17));
        Gdiplus::PointF earPts[7] = {
            {sx + 2.5f * s, sy + 17.0f * s},
            {sx + 2.5f * s, sy + 6.0f * s},
            {sx + 6.0f * s, sy + 2.0f * s},
            {sx + 9.0f * s, sy + 6.2f * s},
            {sx + 13.0f * s, sy + 6.2f * s},
            {sx + 16.0f * s, sy + 2.0f * s},
            {sx + 19.5f * s, sy + 6.0f * s},
        };
        Gdiplus::GraphicsPath cat;
        cat.AddLines(earPts, 7);
        cat.AddLine(sx + 19.5f * s, sy + 6.0f * s, sx + 19.5f * s, sy + 17.0f * s);
        cat.CloseFigure();
        g.FillPath(&catBrush, &cat);
        Gdiplus::SolidBrush white(Gdiplus::Color(alpha, 255, 255, 255));
        g.FillEllipse(&white, sx + 5.0f * s, sy + 9.0f * s, 4.6f * s, 4.6f * s);
        g.FillEllipse(&white, sx + 12.4f * s, sy + 9.0f * s, 4.6f * s, 4.6f * s);
        g.FillEllipse(&catBrush, sx + 6.2f * s, sy + 10.0f * s, 2.5f * s, 2.5f * s);
        g.FillEllipse(&catBrush, sx + 13.4f * s, sy + 10.0f * s, 2.5f * s, 2.5f * s);
        g.FillEllipse(&white, sx + 6.5f * s, sy + 10.2f * s, 1.0f * s, 1.0f * s);
        g.FillEllipse(&white, sx + 13.7f * s, sy + 10.2f * s, 1.0f * s, 1.0f * s);
    } else if (th == 3) { // 1-Bit Duck (crisp unsmoothed pixel squares)
        static const uint16_t duck[12] = {
            0x03C0, 0x0420, 0x0850, 0x081E, 0x0810, 0x0430,
            0x1808, 0x2008, 0x27C8, 0x2008, 0x1FF0, 0x0440
        };
        const auto oldSmooth = g.GetSmoothingMode();
        const auto oldOffset = g.GetPixelOffsetMode();
        g.SetSmoothingMode(Gdiplus::SmoothingModeNone);
        g.SetPixelOffsetMode(Gdiplus::PixelOffsetModeHalf);
        const float cell = std::max(1.0f, std::floor(std::min(boxW / 14.0f, boxH / 12.0f)));
        const float sx = std::floor(ox + (boxW - 14.0f * cell) * 0.5f);
        const float sy = std::floor(oy + (boxH - 12.0f * cell) * 0.5f);
        Gdiplus::SolidBrush ink(Gdiplus::Color(alpha, 28, 28, 28));
        for (int r = 0; r < 12; ++r) {
            for (int c = 0; c < 14; ++c) {
                if ((duck[r] >> (13 - c)) & 1) {
                    g.FillRectangle(&ink, sx + c * cell, sy + r * cell, cell, cell);
                }
            }
        }
        g.SetSmoothingMode(oldSmooth);
        g.SetPixelOffsetMode(oldOffset);
    } else if (th == 4) { // Kaomoji CLI badge
        const int mood = currentKaomojiMood();
        const wchar_t* face = mood == 2 ? L"(×_×)" : mood == 1 ? L"(•_•)" : L"(•‿•)";
        const Gdiplus::Color fg = mood == 2 ? Gdiplus::Color(alpha, 248, 113, 113)
            : mood == 1 ? Gdiplus::Color(alpha, 251, 191, 36) : Gdiplus::Color(alpha, 52, 211, 153);
        const Gdiplus::Color bg = mood == 2 ? Gdiplus::Color(alpha, 41, 28, 30)
            : mood == 1 ? Gdiplus::Color(alpha, 39, 34, 25) : Gdiplus::Color(alpha, 30, 36, 33);
        const Gdiplus::Color bd = mood == 2 ? Gdiplus::Color(alpha, 75, 40, 43)
            : mood == 1 ? Gdiplus::Color(alpha, 70, 58, 33) : Gdiplus::Color(alpha, 46, 59, 52);
        Gdiplus::GraphicsPath pill;
        addRoundedRect(pill, ox, oy + 2.0f, boxW, boxH - 4.0f, 5.0f);
        Gdiplus::SolidBrush bgB(bg);
        Gdiplus::Pen bdP(bd, 1.0f);
        g.FillPath(&bgB, &pill);
        g.DrawPath(&bdP, &pill);
        Gdiplus::Font font(L"Consolas", std::max(7.0f, (boxH - 4.0f) * 0.45f), Gdiplus::FontStyleBold, Gdiplus::UnitPixel);
        Gdiplus::SolidBrush fgB(fg);
        Gdiplus::StringFormat fmt;
        fmt.SetAlignment(Gdiplus::StringAlignmentCenter);
        fmt.SetLineAlignment(Gdiplus::StringAlignmentCenter);
        g.DrawString(face, -1, &font, Gdiplus::RectF(ox, oy + 2.0f, boxW, boxH - 4.0f), &fmt, &fgB);
    } else { // Cobalt Ghost
        const float s = std::min(boxW, boxH) / 18.0f;
        const float sx = ox + (boxW - 16.0f * s) * 0.5f;
        const float sy = oy + (boxH - 18.0f * s) * 0.5f;
        Gdiplus::GraphicsPath gp;
        gp.AddArc(sx + 1.5f * s, sy + 1.5f * s, 13.0f * s, 13.0f * s, 180.0f, 180.0f);
        gp.AddLine(sx + 14.5f * s, sy + 8.0f * s, sx + 14.5f * s, sy + 15.5f * s);
        gp.AddLine(sx + 14.5f * s, sy + 15.5f * s, sx + 11.8f * s, sy + 13.5f * s);
        gp.AddLine(sx + 11.8f * s, sy + 13.5f * s, sx + 9.5f * s, sy + 15.8f * s);
        gp.AddLine(sx + 9.5f * s, sy + 15.8f * s, sx + 6.5f * s, sy + 15.8f * s);
        gp.AddLine(sx + 6.5f * s, sy + 15.8f * s, sx + 4.2f * s, sy + 13.5f * s);
        gp.AddLine(sx + 4.2f * s, sy + 13.5f * s, sx + 1.5f * s, sy + 15.5f * s);
        gp.CloseFigure();
        Gdiplus::SolidBrush ghost(Gdiplus::Color(alpha, 59, 107, 255));
        g.FillPath(&ghost, &gp);
        Gdiplus::SolidBrush eye(Gdiplus::Color(alpha, 248, 250, 252));
        g.FillEllipse(&eye, sx + 4.7f * s, sy + 7.2f * s, 2.2f * s, 2.2f * s);
        g.FillEllipse(&eye, sx + 9.1f * s, sy + 7.2f * s, 2.2f * s, 2.2f * s);
    }
}

static void drawMiniRing(
    Gdiplus::Graphics& g,
    float cx,
    float cy,
    float radius,
    float lineW,
    double value,
    bool outer,
    BYTE alpha,
    const ThemePalette& pal
) {
    if (alpha == 0) return;
    const bool valid = std::isfinite(value) && value >= 0.0 && value <= 100.0 && !gauge.stale;
    const double frac = valid ? ((prefs & 4) ? (100.0 - value) : value) / 100.0 : -1.0;
    const float d = radius * 2.0f;
    const float x = cx - radius;
    const float y = cy - radius;

    if (frac < 0.0) {
        Gdiplus::Pen dashPen(gcol(pal.muted, static_cast<BYTE>(alpha * 0.8f)), lineW);
        Gdiplus::REAL dashes[2] = {2.0f, 2.0f};
        dashPen.SetDashPattern(dashes, 2);
        g.DrawEllipse(&dashPen, x, y, d, d);
        return;
    }

    Gdiplus::Pen trackPen(gcol(pal.muted, static_cast<BYTE>(alpha * 0.24f)), lineW);
    g.DrawEllipse(&trackPen, x, y, d, d);
    if (frac <= 0.0) return;

    const COLORREF col = value <= 20.0 ? pctColor(value, pal) : (outer ? pal.accent : pal.muted);
    Gdiplus::Pen fillPen(gcol(col, alpha), lineW);
    fillPen.SetStartCap(theme == 3 ? Gdiplus::LineCapFlat : Gdiplus::LineCapRound);
    fillPen.SetEndCap(theme == 3 ? Gdiplus::LineCapFlat : Gdiplus::LineCapRound);
    if (frac >= 1.0) {
        g.DrawEllipse(&fillPen, x, y, d, d);
    } else {
        g.DrawArc(&fillPen, x, y, d, d, -90.0f, static_cast<Gdiplus::REAL>(360.0 * frac));
    }
}

static void resetCountdownLine(wchar_t* out, size_t n) {
    const int64_t now = _time64(nullptr);
    auto fmtPart = [](int64_t reset, int64_t cur, wchar_t* buf, size_t sz) {
        if (reset <= 0) { wcscpy_s(buf, sz, lang ? L"N/A" : L"暂不可用"); return; }
        if (reset <= cur) { wcscpy_s(buf, sz, lang ? L"pending" : L"待刷新"); return; }
        const int64_t sec = reset - cur;
        if (sec < 60) { wcscpy_s(buf, sz, lang ? L"<1m" : L"1分钟内"); return; }
        const int64_t d = sec / 86400;
        const int64_t h = (sec / 3600) % 24;
        const int64_t m = (sec / 60) % 60;
        if (lang) {
            if (d) swprintf_s(buf, sz, L"%lldd %lldh", d, h);
            else if (h && m) swprintf_s(buf, sz, L"%lldh %lldm", h, m);
            else if (h) swprintf_s(buf, sz, L"%lldh", h);
            else swprintf_s(buf, sz, L"%lldm", m);
        } else {
            if (d) swprintf_s(buf, sz, L"%lld天%lld小时", d, h);
            else if (h && m) swprintf_s(buf, sz, L"%lld小时%lld分", h, m);
            else if (h) swprintf_s(buf, sz, L"%lld小时", h);
            else swprintf_s(buf, sz, L"%lld分钟", m);
        }
    };
    wchar_t fBuf[48]{}, wBuf[48]{};
    fmtPart(gauge.freset, now, fBuf, 48);
    fmtPart(gauge.wreset, now, wBuf, 48);
    if (lang) swprintf_s(out, n, L"5h resets %s  ·  7d resets %s", fBuf, wBuf);
    else swprintf_s(out, n, L"5h %s后重置  ·  周 %s后重置", fBuf, wBuf);
}

static void drawBarContents(HDC memDc, int cw, int ch, unsigned dpi) {
    RECT r{0, 0, cw, ch};
    const ThemePalette pal = paletteFor(theme);
    const COLORREF bgColor = expanded ? pal.bgExpanded : pal.bg;
    const COLORREF borderColor = dragSnapEdge != 0 ? pal.accent : pal.border;
    const float borderW = (dragSnapEdge != 0 ? 2.0f : pal.borderWidth) * (static_cast<float>(dpi) / 96.0f);
    const bool morph = idleMorphing;
    const double blend = morph ? idleBlend : (idleMinimized ? 1.0 : 0.0);

    if (gdipToken != 0) {
        Gdiplus::Graphics g(memDc);
        g.SetCompositingMode(Gdiplus::CompositingModeSourceCopy);
        g.Clear(barLayered ? Gdiplus::Color(0, 0, 0, 0) : gcol(bgColor));
        g.SetCompositingMode(Gdiplus::CompositingModeSourceOver);
        g.SetSmoothingMode(Gdiplus::SmoothingModeHighQuality);
        g.SetPixelOffsetMode(Gdiplus::PixelOffsetModeHighQuality);
        // Grayscale AA avoids ClearType RGB fringing on dark and transparent-alpha surfaces.
        g.SetTextRenderingHint(Gdiplus::TextRenderingHintAntiAliasGridFit);

        const float minDim = static_cast<float>(std::min(cw, ch));
        const float baseRad = static_cast<float>(px(barCornerRadiusLogical(), dpi));
        const float rad = morph
            ? static_cast<float>(std::min(baseRad, minDim * 0.5f) * (1.0 - blend) + (minDim * 0.5f) * blend)
            : (idleMinimized ? minDim * 0.5f : baseRad);
        const float strokeW = idleMinimized && !morph ? std::max(1.0f, borderW) : borderW;
        const float inset = std::max(1.0f, strokeW * 0.5f + 0.5f);
        Gdiplus::GraphicsPath card;
        if (idleMinimized && !morph) {
            card.AddEllipse(inset, inset, static_cast<float>(cw) - inset * 2.0f, static_cast<float>(ch) - inset * 2.0f);
        } else {
            addRoundedRect(card, inset, inset, static_cast<float>(cw) - inset * 2.0f, static_cast<float>(ch) - inset * 2.0f, rad);
        }
        Gdiplus::SolidBrush fill(gcol(bgColor));
        Gdiplus::Pen stroke(gcol(borderColor), strokeW);
        g.FillPath(&fill, &card);
        g.DrawPath(&stroke, &card);

        const BYTE barAlpha = static_cast<BYTE>(std::llround(255.0 * (morph ? (1.0 - pacer_dock::softStep(blend / 0.55)) : (idleMinimized ? 0.0 : 1.0))));
        const BYTE ringAlpha = static_cast<BYTE>(std::llround(255.0 * (morph ? pacer_dock::softStep((blend - 0.18) / 0.55) : (idleMinimized ? 1.0 : 0.0))));

        // Full quota bar content (drawn at row height so it fades cleanly without squishing).
        if (barAlpha > 2) {
            // Full quota bar content aligned identically to macOS in both collapsed and expanded states.
            const int rowH = px(42, dpi);
            const float fRowH = static_cast<float>(rowH);
            // Drag grip dots (fixed left)
            Gdiplus::SolidBrush gripBrush(gcol(pal.muted, static_cast<BYTE>(barAlpha * 0.55f)));
            const float dotR = static_cast<float>(px(2, dpi));
            for (int j = -1; j <= 1; ++j) {
                g.FillEllipse(&gripBrush, static_cast<float>(px(7, dpi)), fRowH * 0.5f - dotR * 0.5f + j * px(4, dpi), dotR, dotR);
            }

            // Mascot icon (fixed left)
            const float mascotW = static_cast<float>(px(theme == 4 ? 38 : 22, dpi));
            const float mascotH = static_cast<float>(px(20, dpi));
            drawMascot(g, static_cast<float>(px(16, dpi)), (fRowH - mascotH) * 0.5f, mascotW, mascotH, theme, barAlpha);

            const int mode = prefs & 3;
            const bool plusShown = PacerAddEnabled() && (mode > 0 || expanded);
            const RECT plusRc = plusHitRect(r, dpi);
            const float divX = plusShown
                ? static_cast<float>(r.right - px(71, dpi))
                : static_cast<float>(r.right - px(35, dpi));
            const float sumX = static_cast<float>(px(theme == 4 ? 60 : 44, dpi));
            const float sumRight = divX - static_cast<float>(px(6, dpi));
            const float sumAvail = std::max(40.0f, sumRight - sumX);
            const float sumCenterX = sumX + sumAvail * 0.5f;

            Gdiplus::Font mainFont(L"Microsoft YaHei UI", static_cast<float>(px(12, dpi)), Gdiplus::FontStyleBold, Gdiplus::UnitPixel);
            Gdiplus::Font smallFont(L"Microsoft YaHei UI", static_cast<float>(px(12, dpi)), Gdiplus::FontStyleRegular, Gdiplus::UnitPixel);
            Gdiplus::StringFormat fmtTypo(Gdiplus::StringFormat::GenericTypographic());
            fmtTypo.SetLineAlignment(Gdiplus::StringAlignmentCenter);
            fmtTypo.SetFormatFlags(fmtTypo.GetFormatFlags() | Gdiplus::StringFormatFlagsNoWrap | Gdiplus::StringFormatFlagsMeasureTrailingSpaces);
            Gdiplus::StringFormat fmtCenter;
            fmtCenter.SetAlignment(Gdiplus::StringAlignmentCenter);
            fmtCenter.SetLineAlignment(Gdiplus::StringAlignmentCenter);

            if (!gauge.ready || gauge.stale) {
                const wchar_t* label = gauge.stale ? (lang ? L"Stale" : L"已过期") : (lang ? L"Waiting" : L"等待连接");
                Gdiplus::SolidBrush inkB(gcol(gauge.stale ? statusColor(0, false, true, pal) : pal.muted, barAlpha));
                g.DrawString(label, -1, &mainFont, Gdiplus::RectF(sumX, 0.0f, sumAvail, fRowH), &fmtCenter, &inkB);
            } else {
                const bool usedMode = (prefs & 4) != 0;
                const double fDisp = usedMode ? (100.0 - gauge.five) : gauge.five;
                const double wDisp = usedMode ? (100.0 - gauge.week) : gauge.week;
                const double minRem = std::min(gauge.five, gauge.week);
                wchar_t s5[24]{}, sW[24]{}, qBuf[32]{}, stBuf[48]{};
                swprintf_s(s5, L"%.0f%%", fDisp);
                swprintf_s(sW, L"%.0f%%", wDisp);
                const wchar_t* modeWord = lang
                    ? (usedMode ? L" used" : L" left")
                    : (usedMode ? L" 已用" : L" 剩余");
                const wchar_t* wkPrefix = lang ? L"  ·  Wk " : L"  ·  周 ";

                struct Seg {
                    const wchar_t* text;
                    COLORREF color;
                    const Gdiplus::Font* font;
                    float width;
                };
                Seg segs[10]{};
                int segCount = 0;
                auto pushSeg = [&](const wchar_t* t, COLORREF c, const Gdiplus::Font* f) {
                    if (segCount >= 10 || !t || !*t) return;
                    Gdiplus::RectF meas;
                    g.MeasureString(t, -1, f, Gdiplus::PointF(0, 0), &fmtTypo, &meas);
                    segs[segCount++] = Seg{t, c, f, meas.Width};
                };

                // Identical format in collapsed and expanded states (matches macOS capsule.m).
                pushSeg(L"5h ", pal.muted, &smallFont);
                pushSeg(s5, pctColor(gauge.five, pal), &mainFont);
                pushSeg(wkPrefix, pal.muted, &smallFont);
                pushSeg(sW, pctColor(gauge.week, pal), &mainFont);
                pushSeg(modeWord, pal.muted, &smallFont);
                if (mode > 0) {
                    swprintf_s(qBuf, lang ? L"  │  %d queued" : L"  │  待发 %d", gauge.wait);
                    pushSeg(qBuf, gauge.wait > 0 ? pal.ink : pal.muted, &smallFont);
                }
                if (gauge.attention || gauge.guard) {
                    swprintf_s(stBuf, L"  %s%s",
                        gauge.guard ? (lang ? L"Guard" : L"已保护") : L"",
                        gauge.attention ? (gauge.guard ? (lang ? L" · Check" : L" · 核对") : (lang ? L"Check" : L"需核对")) : L"");
                    pushSeg(stBuf, statusColor(minRem, gauge.guard != 0, gauge.attention != 0, pal), &smallFont);
                }

                float totalW = 0.0f;
                for (int i = 0; i < segCount; ++i) totalW += segs[i].width;
                // Center the complete text run inside [sumX, sumRight].
                float cx = sumX + std::max(0.0f, (sumAvail - totalW) * 0.5f);
                for (int i = 0; i < segCount; ++i) {
                    if (cx >= sumRight) break;
                    Gdiplus::SolidBrush br(gcol(segs[i].color, barAlpha));
                    g.DrawString(segs[i].text, -1, segs[i].font,
                        Gdiplus::RectF(cx, 0.0f, std::max(1.0f, sumRight - cx), fRowH),
                        &fmtTypo, &br);
                    cx += segs[i].width;
                }
            }

            // Right action divider (fixed distance from right edge)
            Gdiplus::Pen divPen(gcol(pal.border, static_cast<BYTE>(barAlpha * 0.85f)), 1.0f);
            g.DrawLine(&divPen, divX, static_cast<float>(px(11, dpi)), divX, fRowH - static_cast<float>(px(11, dpi)));

            // + button (matches macOS [w-70, w-34])
            if (plusShown) {
                Gdiplus::SolidBrush plusB(gcol(pal.accent, barAlpha));
                Gdiplus::Font plusFont(L"Microsoft YaHei UI", static_cast<float>(px(16, dpi)), Gdiplus::FontStyleRegular, Gdiplus::UnitPixel);
                g.DrawString(L"＋", -1, &plusFont,
                    Gdiplus::RectF(static_cast<float>(plusRc.left), 0.0f,
                        static_cast<float>(plusRc.right - plusRc.left), fRowH),
                    &fmtCenter, &plusB);
            }

            // Crisp vector dropdown chevron (centered in [w-34, w])
            Gdiplus::Pen chevPen(gcol(pal.muted, barAlpha), std::max(1.25f, static_cast<float>(px(1, dpi)) * 1.4f));
            chevPen.SetStartCap(Gdiplus::LineCapRound);
            chevPen.SetEndCap(Gdiplus::LineCapRound);
            chevPen.SetLineJoin(Gdiplus::LineJoinRound);
            const float cvx = static_cast<float>(r.right - px(17, dpi));
            const float cvy = fRowH * 0.5f;
            const float cSpanX = static_cast<float>(px(4, dpi));
            const float cSpanY = static_cast<float>(px(2, dpi));
            const bool pointUp = expanded ? !expandedUp : expandedUp;
            Gdiplus::PointF chevPts[3] = {
                {cvx - cSpanX, pointUp ? (cvy + cSpanY) : (cvy - cSpanY)},
                {cvx,          pointUp ? (cvy - cSpanY) : (cvy + cSpanY)},
                {cvx + cSpanX, pointUp ? (cvy + cSpanY) : (cvy - cSpanY)},
            };
            g.DrawLines(&chevPen, chevPts, 3);

            // Detailed mode row 2: reset countdown centered horizontally with the summary text.
            if (mode == 2 && gauge.ready && !gauge.stale && ch >= px(58, dpi)) {
                wchar_t detailText[128]{};
                resetCountdownLine(detailText, 128);
                Gdiplus::SolidBrush detB(gcol(pal.muted, barAlpha));
                const float detW = std::min(static_cast<float>(cw - px(20, dpi)), static_cast<float>(px(360, dpi)));
                const float detX = std::max(static_cast<float>(px(10, dpi)), sumCenterX - detW * 0.5f);
                g.DrawString(detailText, -1, &smallFont,
                    Gdiplus::RectF(detX, fRowH - static_cast<float>(px(6, dpi)), detW, static_cast<float>(px(22, dpi))),
                    &fmtCenter, &detB);
            }
        }

        // Circular dual-ring capsule content (outer = 5h, inner = weekly, center = pending count).
        if (ringAlpha > 2) {
            const float d = static_cast<float>(std::min(cw, ch));
            const float scale = d / static_cast<float>(px(idleDiameterLogical, dpi));
            const float cx = d * 0.5f;
            const float cy = static_cast<float>(ch) * 0.5f;
            drawMiniRing(g, cx, cy, static_cast<float>(px(20, dpi)) * scale,
                std::max(2.0f, static_cast<float>(px(3, dpi)) * scale), gauge.five, true, ringAlpha, pal);
            drawMiniRing(g, cx, cy, static_cast<float>(px(14, dpi)) * scale,
                std::max(1.8f, static_cast<float>(px(2, dpi)) * scale * 1.25f), gauge.week, false, ringAlpha, pal);
            wchar_t cnt[16]{};
            if (gauge.stale) wcscpy_s(cnt, L"–");
            else swprintf_s(cnt, L"%d", std::max(0, gauge.wait));
            g.SetTextRenderingHint(Gdiplus::TextRenderingHintAntiAlias);
            Gdiplus::Font cntFont(L"Segoe UI", std::max(8.0f, static_cast<float>(px(13, dpi)) * scale),
                Gdiplus::FontStyleBold, Gdiplus::UnitPixel);
            Gdiplus::SolidBrush cntB(gcol(pal.ink, ringAlpha));
            Gdiplus::StringFormat fmtCenter(Gdiplus::StringFormat::GenericTypographic());
            fmtCenter.SetAlignment(Gdiplus::StringAlignmentCenter);
            fmtCenter.SetLineAlignment(Gdiplus::StringAlignmentCenter);
            g.DrawString(cnt, -1, &cntFont,
                Gdiplus::RectF(cx - d * 0.5f, cy - d * 0.5f, d, d), &fmtCenter, &cntB);
        }
    } else {
        HBRUSH bg = CreateSolidBrush(bgColor);
        FillRect(memDc, &r, bg);
        DeleteObject(bg);
    }
}

static void renderBar(const Rect* explicitFrame) {
    if (!bar || !barLayered) return;
    const Rect frame = explicitFrame ? *explicitFrame : windowRect(bar);
    const int cw = frame.width();
    const int ch = frame.height();
    if (cw <= 0 || ch <= 0) return;

    HDC screenDc = GetDC(nullptr);
    if (!screenDc) return;
    HDC memDc = CreateCompatibleDC(screenDc);
    BITMAPINFO bmi{};
    bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
    bmi.bmiHeader.biWidth = cw;
    bmi.bmiHeader.biHeight = -ch; // top-down DIB
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;
    void* bits = nullptr;
    HBITMAP memBmp = CreateDIBSection(screenDc, &bmi, DIB_RGB_COLORS, &bits, nullptr, 0);
    if (memBmp && memDc) {
        auto oldBmp = SelectObject(memDc, memBmp);
        drawBarContents(memDc, cw, ch, dpiFor(bar));
        POINT ptDst{frame.left, frame.top};
        POINT ptSrc{0, 0};
        SIZE sz{cw, ch};
        const BYTE constAlpha = static_cast<BYTE>(std::llround(255.0 * pacer_dock::unit(fadeAlpha)));
        BLENDFUNCTION bf{AC_SRC_OVER, 0, constAlpha, AC_SRC_ALPHA};
        UpdateLayeredWindow(bar, screenDc, &ptDst, &sz, memDc, &ptSrc, 0, &bf, ULW_ALPHA);
        SelectObject(memDc, oldBmp);
    }
    if (memBmp) DeleteObject(memBmp);
    if (memDc) DeleteDC(memDc);
    ReleaseDC(nullptr, screenDc);
}

static void paint(HWND w) {
    PAINTSTRUCT ps;
    HDC screenDc = BeginPaint(w, &ps);
    if (!barLayered) {
        RECT r;
        GetClientRect(w, &r);
        const int cw = r.right - r.left;
        const int ch = r.bottom - r.top;
        if (cw > 0 && ch > 0) {
            HDC memDc = CreateCompatibleDC(screenDc);
            HBITMAP memBmp = CreateCompatibleBitmap(screenDc, cw, ch);
            auto oldBmp = SelectObject(memDc, memBmp);
            drawBarContents(memDc, cw, ch, dpiFor(w));
            BitBlt(screenDc, 0, 0, cw, ch, memDc, 0, 0, SRCCOPY);
            SelectObject(memDc, oldBmp);
            DeleteObject(memBmp);
            DeleteDC(memDc);
        }
    }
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
    if (hadSnap && bar) invalidateBar();
    if (!moved) {
        if (commit && navigate) {
            if (idleMinimized) {
                setIdleMinimized(false, true);
            }
            navigate(expanded ? 7 : 0);
        }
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
    const Rect before = bar ? ((idleMinimized || idleMorphing) && !restingBarRect.empty() ? restingBarRect : windowRect(bar)) : Rect{};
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
    configureIdleTimer();
    layout();
    invalidateBar();
}

extern "C" void PacerSetHostPid(int pid) {
    InterlockedExchange(&pendingHostPid, pid > 0 ? pid : 0);
    if (bar) PostMessageW(bar, hostChangedMsg, 0, 0);
}

static void menu() {
    ++idleMenuDepth;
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

    HMENU langMenu = CreatePopupMenu();
    AppendMenuW(langMenu, MF_STRING | (lang == 0 ? MF_CHECKED : 0), 200, L"中文");
    AppendMenuW(langMenu, MF_STRING | (lang == 1 ? MF_CHECKED : 0), 201, L"English");
    AppendMenuW(m, MF_POPUP, reinterpret_cast<UINT_PTR>(langMenu), lang ? L"Language" : L"语言");

    HMENU themeMenu = CreatePopupMenu();
    const wchar_t* themeNamesZh[6] = {
        L"像素小怪兽", L"暖白小机器人", L"探头黑猫", L"1-Bit 像素鸭", L"终端颜文字", L"深空小幽灵"
    };
    const wchar_t* themeNamesEn[6] = {
        L"Pixel Monster", L"Paper Bot", L"Sage Cat", L"1-Bit Duck", L"Kaomoji CLI", L"Cobalt Ghost"
    };
    for (int i = 0; i < 6; ++i) {
        AppendMenuW(themeMenu, MF_STRING | (theme == i ? MF_CHECKED : 0),
            300 + i, lang ? themeNamesEn[i] : themeNamesZh[i]);
    }
    AppendMenuW(m, MF_POPUP, reinterpret_cast<UINT_PTR>(themeMenu), lang ? L"Theme" : L"主题");

    AppendMenuW(m, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(m, MF_STRING, 4, lang ? L"Quit" : L"退出");
    POINT p;
    GetCursorPos(&p);
    SetForegroundWindow(bar);
    const int id = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, bar, nullptr);
    DestroyMenu(m); // destroys attached submenus too
    PostMessageW(bar, WM_NULL, 0, 0);
    if (idleMenuDepth > 0) --idleMenuDepth;

    if (id == 3) { PacerCapsuleSet(prefs ^ 16); if (navigate) navigate(9); }
    else if (id == 64) { PacerCapsuleSet(prefs ^ 64); if (navigate) navigate(9); }
    else if (id == 200 || id == 201) {
        lang = id - 200;
        if (persist) put(settings, L"Lang", static_cast<DWORD>(lang));
        invalidateBar();
        if (navigate) navigate(9);
    } else if (id >= 300 && id <= 305) {
        theme = id - 300;
        if (persist) put(settings, L"Theme", static_cast<DWORD>(theme));
        applyPanelDwmTheme();
        if (bar && !idleMinimized && !idleMorphing) {
            const Rect br = windowRect(bar);
            updateBarRegion(br.width(), br.height(), px(barCornerRadiusLogical() * 2), false);
        }
        invalidateBar();
        if (navigate) navigate(9);
    } else if (id && navigate) {
        navigate(id == 10 ? 0 : id);
    }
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
        invalidateBar();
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
        if (lp == WM_LBUTTONUP && navigate) navigate(0);
        if (lp == WM_RBUTTONUP) menu();
        return 0;
    case WM_RBUTTONUP:
        menu();
        return 0;
    case WM_MOUSELEAVE:
        trackingMouse = false;
        checkIdlePointer();
        return 0;
    case WM_MOUSEMOVE:
        if (!trackingMouse && !testing) {
            TRACKMOUSEEVENT tme{sizeof(tme), TME_LEAVE, w, 0};
            trackingMouse = TrackMouseEvent(&tme) != FALSE;
        }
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
            if (dragSnapEdge != prevSnap) invalidateBar();
            return 0;
        }
        if (idleMinimized && (prefs & 128)) {
            setIdleMinimized(false, true);
        }
        return 0;
    case WM_TIMER:
        if (wp == timerHostPoll) {
            refreshHostState();
            return 0;
        }
        if (wp == timerIdleMorph) {
            applyMorphFrame(GetTickCount64());
            return 0;
        }
        if (wp == timerIdlePoll) {
            checkIdlePointer();
            return 0;
        }
        if (wp == timerFade) {
            advanceFade(GetTickCount64());
            return 0;
        }
        if (wp == timerExpandAnim) {
            advanceExpandAnim(GetTickCount64());
            return 0;
        }
        return 0;
    case WM_LBUTTONDOWN: {
        RECT r;
        GetClientRect(w, &r);
        const unsigned dpi = dpiFor(w);
        if (!idleMinimized && !idleMorphing && PacerAddEnabled() && (((prefs & 3) > 0) || expanded)) {
            const RECT pr = plusHitRect(r, dpi);
            const int mx = GET_X_LPARAM(lp);
            const int my = GET_Y_LPARAM(lp);
            if (mx >= pr.left && mx <= pr.right && my >= pr.top && my <= pr.bottom) {
                if (navigate) navigate(1);
                return 0;
            }
        }
        if (idleMinimized || idleMorphing) {
            setIdleMinimized(false, false);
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
        if (navigate) navigate(4);
        return 0;
    case WM_DESTROY:
        unhookHostEvents();
        stopIdleMorph();
        if (bar) {
            KillTimer(bar, timerIdlePoll);
            KillTimer(bar, timerFade);
            KillTimer(bar, timerExpandAnim);
        }
        if (trayAdded) Shell_NotifyIconW(NIM_DELETE, &tray);
        if (gdipToken != 0) {
            Gdiplus::GdiplusShutdown(gdipToken);
            gdipToken = 0;
        }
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
    if (gdipToken == 0) {
        Gdiplus::GdiplusStartupInput input;
        Gdiplus::GdiplusStartup(&gdipToken, &input, nullptr);
    }
    if (persist) {
        prefs = get(settings, L"Prefs", 9) & 255;
        theme = get(settings, L"Theme", 0) % 6;
        lang = get(settings, L"Lang", 0) & 1;
        loadDockState();
    } else {
        anchor = Anchor{(prefs & 64) ? 0 : 1, 0.5, 0, 0};
        pendingDockRebase = false;
        hasDetachedPos = false;
        customWidth = 416;
        customHeight = 560;
    }
    WNDCLASSW wc{};
    wc.lpfnWndProc = proc;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    wc.lpszClassName = L"CodexPacerQuota";
    RegisterClassW(&wc);
    const Rect work = monitorWorkForRect(Rect{0, 0, 1, 1});
    const int initW = 416;
    const int initH = 42;
    const int initX = hasDetachedPos ? detachedX : work.right - initW - 16;
    const int initY = hasDetachedPos ? detachedY : work.top + 16;
    barLayered = gdipToken != 0;
    if (!testing && barLayered) {
        fadeAlpha = 0.0;
        logicalVisible = false;
    }
    const DWORD barEx = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | (barLayered ? WS_EX_LAYERED : 0);
    bar = CreateWindowExW(barEx, wc.lpszClassName, L"Codex Pacer",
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
        configureIdleTimer();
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
    if (idleMinimized || idleMorphing) setIdleMinimized(false, false);

    const bool reversing = expandAnimating && expandHiding;
    const bool wasExpanded = !reversing && expanded && IsWindowVisible(panel) != 0;
    const Rect fromBar = windowRect(bar);
    expanded = true;
    expandHiding = false;
    dropdownFocus.hostActive = hostPid > 0 && foregroundPid() == static_cast<DWORD>(hostPid);

    // Compute exact destination rects before Tao calls window.show().
    const unsigned dpi = activeBarDpi();
    const bool docked = !(prefs & 64) && anchor.edge != 0;
    Rect hostWork{}, screenWork{};
    const Rect baseBar = computeRestingBar(dpi, &hostWork, &screenWork, nullptr);
    const int expandW = px(pacer_dock::clampCustomWidth(customWidth), dpi);
    const int expandH = px(pacer_dock::clampCustomHeight(customHeight), dpi);
    const int minPanelH = px(340, dpi);
    const int gap = px(4, dpi);
    Rect seed = baseBar;
    if (docked && !hostWork.empty() && anchor.ratio > 0.3 && anchor.ratio < 0.7) {
        const int cx = baseBar.midX();
        seed = Rect{cx - expandW / 2, baseBar.top, cx + expandW / 2, baseBar.bottom};
    }
    const ExpandedLayout ex = pacer_dock::computeExpandedLayout(
        seed, expandW, expandH, minPanelH, gap, hostWork, screenWork, docked ? anchor.edge : 0);
    if (expandedUp != ex.expandUp) {
        expandedUp = ex.expandUp;
        SetWindowPos(panel, nullptr, 0, 0, 0, 0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    SetWindowPos(panel, nullptr, ex.panel.left, ex.panel.top,
        ex.panel.width(), ex.panel.height(), SWP_NOZORDER | SWP_NOACTIVATE);
    if (!wasExpanded || reversing) {
        logicalVisible = true;
        fadeAlpha = 1.0;
        fading = false;
        KillTimer(bar, timerFade);
        startExpandAnim(true, fromBar, ex.bar, ex.panel);
    } else {
        layout();
    }
}
extern "C" int PacerBeginCollapse() {
    if (testing || !bar || !panel || !expanded || IsWindowVisible(panel) == 0) return 0;
    if (expandAnimating && expandHiding) return 1;
    const unsigned dpi = activeBarDpi();
    Rect hostWork{}, screenWork{};
    const Rect resting = computeRestingBar(dpi, &hostWork, &screenWork, nullptr);
    const Rect curBar = windowRect(bar);
    const Rect curPanel = windowRect(panel);
    startExpandAnim(false, curBar, resting, curPanel);
    return 1;
}
extern "C" void PacerAfterCollapse() {
    if (testing || !bar) return;
    KillTimer(bar, timerExpandAnim);
    expandAnimating = false;
    expandProgress = 0.0;
    expandHiding = false;
    expanded = false;
    resetPanelAnimSurface();
    layout();
    configureIdleTimer();
}
extern "C" void PacerSyncOrder() {
    if (testing || !bar) return;
    const bool hostVisible = fixtureMode || !targetFrame.empty();
    const bool wantVisible = expanded || (!(prefs & 16) && ((prefs & 8) || hostVisible));
    syncOrder(wantVisible);
}
extern "C" void PacerCapsuleSetTheme(int t) {
    theme = std::max(0, std::min(5, t));
    if (persist) put(settings, L"Theme", static_cast<DWORD>(theme));
    applyPanelDwmTheme();
    if (bar && !idleMinimized && !idleMorphing) {
        const Rect br = windowRect(bar);
        updateBarRegion(br.width(), br.height(), px(barCornerRadiusLogical() * 2), false);
    }
    invalidateBar();
}
extern "C" int PacerCapsuleLang() { return lang; }
extern "C" void PacerCapsuleSetLang(int l) {
    lang = l == 1 ? 1 : 0;
    if (persist) put(settings, L"Lang", static_cast<DWORD>(lang));
    invalidateBar();
}
extern "C" void PacerSetEditing(int v) {
    editing = v != 0;
    invalidateBar();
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
    const RECT pr = plusHitRect(r, dpiFor(bar));
    SendMessageW(bar, WM_LBUTTONDOWN, MK_LBUTTON, MAKELPARAM((pr.left + pr.right) / 2, (pr.top + pr.bottom) / 2));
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
