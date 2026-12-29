// Win32 peer of capsule.rs. Only the UI thread owns HWNDs and tray state.
// Worker updates carry aggregate numbers, never text, accounts or thread IDs.
#define UNICODE
#define _UNICODE
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <windowsx.h>
#include <shellapi.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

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
static const UINT refresh = WM_APP+10, trayClick = WM_APP+11;
static bool testing, persist, editing, trayAdded, mini;
static int prefs = 9, theme, lang;
static const wchar_t *settings;
static const wchar_t *appKey = L"Software\\Codex Pacer";
static DWORD get(const wchar_t *key, const wchar_t *name, DWORD fallback) {
    DWORD v, n = sizeof(v);
    return RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, nullptr, &v, &n)
        == ERROR_SUCCESS ? v : fallback;
}
static void put(const wchar_t *key, const wchar_t *name, DWORD value) {
    RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD, &value, sizeof(value));
}
static int px(int n) { return MulDiv(n, GetDpiForWindow(bar), 96); }

extern "C" int PacerCanHide() {
    return testing || trayAdded || (bar && !(prefs & 16));
}
extern "C" int PacerAddEnabled() { return gauge.ready && !editing && !gauge.stale; }
static void layout() {
    RECT work{}, r{};
    MONITORINFO mi = {sizeof(mi)};
    GetMonitorInfoW(MonitorFromWindow(bar,MONITOR_DEFAULTTONEAREST), &mi);
    work = mi.rcWork;
    GetWindowRect(bar, &r);
    const int w = px(mini ? 104 : (prefs & 3) == 0 ? 238 : 310);
    const int h = px(!mini && (prefs & 3) == 2 ? 68 : 42);
    int x = (prefs & 64) ? r.left : work.right-w-px(16);
    int y = r.top;
    x = max(work.left, min(x,work.right-w));
    y = max(work.top, min(y,work.bottom-h));
    SetWindowPos(bar, prefs & 8 ? HWND_TOPMOST : HWND_NOTOPMOST, x, y, w, h,
        SWP_NOACTIVATE | (testing || (prefs & 16) ? SWP_HIDEWINDOW : SWP_SHOWWINDOW));
    SetWindowRgn(bar, CreateRoundRectRgn(0,0,w+1,h+1,px(24),px(24)), TRUE);
    InvalidateRect(bar,nullptr,TRUE);
}
static void summary(wchar_t *text, size_t n) {
    if (!gauge.ready || gauge.stale) {
        swprintf_s(text,n,L"Codex Pacer   %s",gauge.stale ? (lang ? L"Stale" : L"已过期") :
                   (lang ? L"Waiting" : L"等待连接"));
        return;
    }
    swprintf_s(text,n,L"5h  %.0f%%     %s  %.0f%%",prefs & 4 ? 100-gauge.five : gauge.five,
        lang ? L"7d" : L"周",prefs & 4 ? 100-gauge.week : gauge.week);
}
static void paint(HWND w) {
    PAINTSTRUCT ps;
    HDC dc = BeginPaint(w,&ps);
    RECT r; GetClientRect(w,&r);
    const COLORREF accents[] = {RGB(91,229,183),RGB(255,197,129),RGB(171,216,140),
                                RGB(255,212,77),RGB(81,243,121),RGB(139,175,255)};
    COLORREF accent = gauge.attention ? RGB(255,161,110) : accents[theme];
    HBRUSH bg = CreateSolidBrush(RGB(24,31,43));
    FillRect(dc,&r,bg); DeleteObject(bg);
    SetBkMode(dc, TRANSPARENT);
    HFONT font = CreateFontW(-px(14),0,0,0,FW_SEMIBOLD,0,0,0,DEFAULT_CHARSET,
        0,0,CLEARTYPE_QUALITY,0,L"Microsoft YaHei UI");
    auto old = SelectObject(dc,font);
    wchar_t text[128];
    summary(text,128);
    SetTextColor(dc,accent);
    TextOutW(dc,px(11),px(10),gauge.guard ? L"Ⅱ" : L"●",1);
    if (mini) {
        if (gauge.ready && !gauge.stale) swprintf_s(text,L"%.0f%%",min(gauge.five,gauge.week));
        else wcscpy_s(text,L"Pacer");
    }
    SetTextColor(dc,RGB(244,246,251));
    TextOutW(dc,px(32),px(10),text,lstrlenW(text));
    if (!mini && (prefs & 3) != 0) {
        swprintf_s(text,L"× %d",gauge.wait);
        SetTextColor(dc,RGB(174,191,210));
        TextOutW(dc,px(209),px(10),text,lstrlenW(text));
    }
    if (!mini && PacerAddEnabled()) {
        SetTextColor(dc,accent);
        TextOutW(dc,r.right-px(30),px(10),L"＋",1);
    }
    if (!mini && (prefs & 3) == 2 && gauge.ready && !gauge.stale) {
        struct tm a{}, b{};
        if (!_localtime64_s(&a,&gauge.freset) && !_localtime64_s(&b,&gauge.wreset)) {
            swprintf_s(text,L"%s    %02d:%02d     %02d/%02d  %02d:%02d",lang ? L"Resets" : L"重置",
                       a.tm_hour,a.tm_min,b.tm_mon+1,b.tm_mday,b.tm_hour,b.tm_min);
            TextOutW(dc,px(32),px(36),text,lstrlenW(text));
        }
    }
    SelectObject(dc,old); DeleteObject(font);
    EndPaint(w,&ps);
}
extern "C" void PacerCapsuleSet(int value) {
    prefs=value;
    if (persist) put(settings,L"Prefs",prefs);
    if (!bar) return;
    mini=false;
    SetTimer(bar,1,8000,nullptr);
    layout();
}
static void menu() {
    HMENU m=CreatePopupMenu();
    AppendMenuW(m,MF_STRING,10,lang ? L"Open Codex Pacer" : L"打开 Codex Pacer");
    AppendMenuW(m,MF_STRING | (PacerAddEnabled()?0:MF_GRAYED),1,lang ? L"New message" : L"新建定时消息");
    AppendMenuW(m,MF_STRING | (prefs&16?0:MF_CHECKED),3,lang ? L"Floating bar" : L"显示浮窗");
    AppendMenuW(m,MF_SEPARATOR,0,nullptr);
    AppendMenuW(m,MF_STRING,4,lang ? L"Quit" : L"退出");
    POINT p; GetCursorPos(&p);
    SetForegroundWindow(bar);
    int id=TrackPopupMenu(m,TPM_RETURNCMD | TPM_RIGHTBUTTON,p.x,p.y,0,bar,nullptr);
    DestroyMenu(m);
    PostMessageW(bar,WM_NULL,0,0);
    if (id==3) { PacerCapsuleSet(prefs^16); navigate(9); }
    else if (id) navigate(id==10 ? 0 : id);
}
static LRESULT CALLBACK proc(HWND w, UINT msg, WPARAM wp, LPARAM lp) {
    if (restart && msg==restart && !testing) {
        trayAdded = !!Shell_NotifyIconW(NIM_ADD,&tray);
        return 0;
    }
    switch(msg) {
    case refresh:
        AcquireSRWLockShared(&gaugeLock); gauge=pending; ReleaseSRWLockShared(&gaugeLock);
        InvalidateRect(w,nullptr,FALSE);
        if (trayAdded) {
            summary(tray.szTip,ARRAYSIZE(tray.szTip));
            Shell_NotifyIconW(NIM_MODIFY,&tray);
        }
        return 0;
    case WM_PAINT: paint(w); return 0;
    case WM_TIMECHANGE: case WM_POWERBROADCAST:
        if (msg!=WM_POWERBROADCAST || wp==PBT_APMRESUMEAUTOMATIC) {
            _tzset();
            if(clockChanged) clockChanged();
        }
        return TRUE;
    case WM_DISPLAYCHANGE: case WM_DPICHANGED: if (bar) layout(); return 0;
    case trayClick:
        if (lp==WM_LBUTTONUP) navigate(0);
        if (lp==WM_RBUTTONUP) menu();
        return 0;
    case WM_RBUTTONUP: menu(); return 0;
    case WM_MOUSEMOVE:
        if (mini) { mini=false; layout(); }
        SetTimer(w,1,8000,nullptr);
        return 0;
    case WM_TIMER: {
        POINT p; GetCursorPos(&p);
        if ((prefs&128) && WindowFromPoint(p)!=w && !gauge.attention) {
            mini=true; layout(); KillTimer(w,1);
        }
        return 0;
    }
    case WM_LBUTTONDOWN: {
        RECT r; GetClientRect(w,&r);
        if (!mini && GET_X_LPARAM(lp)>r.right-px(42) && PacerAddEnabled()) navigate(1);
        else {
            POINT p; GetCursorPos(&p);
            if (DragDetect(w,p)) {
                SendMessageW(w,WM_NCLBUTTONDOWN,HTCAPTION,MAKELPARAM(p.x,p.y));
                layout();
            } else navigate(0);
        }
        return 0;
    }
    case WM_CLOSE: navigate(4); return 0;
    case WM_DESTROY: if (trayAdded) Shell_NotifyIconW(NIM_DELETE,&tray); return 0;
    }
    return DefWindowProcW(w,msg,wp,lp);
}
extern "C" void PacerStartCapsule(void *window,int fixture,int save,int test,void (*action)(int)) {
    panel=(HWND)window; navigate=action; testing=test!=0; persist=save!=0;
    settings=fixture ? L"Software\\Codex Pacer\\Demo" : appKey;
    if (persist) {
        prefs=get(settings,L"Prefs",9)&255;
        theme=get(settings,L"Theme",0)%6;
        lang=get(settings,L"Lang",0)&1;
    }
    WNDCLASSW wc{};
    wc.lpfnWndProc=proc; wc.hInstance=GetModuleHandleW(nullptr);
    wc.hCursor=LoadCursorW(nullptr,IDC_ARROW);
    wc.lpszClassName=L"CodexPacerQuota";
    RegisterClassW(&wc);
    bar=CreateWindowExW(WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE,wc.lpszClassName,L"Codex Pacer",
        WS_POPUP,120,100,310,42,nullptr,nullptr,wc.hInstance,nullptr);
    if (!bar) return;
    if (!testing) {
        restart=RegisterWindowMessageW(L"TaskbarCreated");
        tray.cbSize=sizeof(tray); tray.hWnd=bar; tray.uID=1;
        tray.uFlags=NIF_MESSAGE|NIF_ICON|NIF_TIP; tray.uCallbackMessage=trayClick;
        wchar_t exe[MAX_PATH]{};
        if(GetModuleFileNameW(nullptr,exe,MAX_PATH)<MAX_PATH) tray.hIcon=ExtractIconW(wc.hInstance,exe,0);
        if((UINT_PTR)tray.hIcon<=1) tray.hIcon=LoadIconW(nullptr,IDI_APPLICATION);
        wcscpy_s(tray.szTip,L"Codex Pacer");
        trayAdded=!!Shell_NotifyIconW(NIM_ADD,&tray);
        SetTimer(bar,1,8000,nullptr);
    }
    layout();
}
extern "C" void PacerShowGauge(Gauge v) {
    AcquireSRWLockExclusive(&gaugeLock); pending=v; ReleaseSRWLockExclusive(&gaugeLock);
    if (bar) PostMessageW(bar,refresh,0,0);
}
extern "C" int PacerCapsulePrefs() {return prefs;}
extern "C" int PacerCapsuleTheme() {return theme;}
extern "C" void PacerCapsuleSetTheme(int t) {theme=t; if(persist) put(settings,L"Theme",t); if (bar) InvalidateRect(bar,nullptr,FALSE);}
extern "C" int PacerCapsuleLang() {return lang;}
extern "C" void PacerCapsuleSetLang(int l) {lang=l; if(persist) put(settings,L"Lang",l); if (bar) InvalidateRect(bar,nullptr,FALSE);}
extern "C" void PacerSetEditing(int v) {editing=v!=0; if (bar) InvalidateRect(bar,nullptr,FALSE);}
extern "C" int PacerGaugeTest() {
    wchar_t text[128]; summary(text,128);
    return testing && IsWindow(bar) && gauge.ready && wcsstr(text,L"5h");
}
extern "C" int PacerCheckClickAdd() {
    if (!testing || !bar || !PacerAddEnabled()) return 0;
    RECT r;
    if (!GetClientRect(bar,&r)) return 0;
    SendMessageW(bar,WM_LBUTTONDOWN,MK_LBUTTON,MAKELPARAM(r.right-px(24),px(18)));
    return 1;
}
extern "C" void PacerStartClock(void (*callback)()) {clockChanged=callback;}
extern "C" int PacerConfirmQuit() {
    return MessageBoxW(panel,lang ? L"Scheduled work will pause. Quit?" : L"退出后定时任务将暂停。确认退出？",
        L"Codex Pacer",MB_YESNO|MB_DEFBUTTON2|MB_ICONWARNING)==IDYES;
}
// Demo notification routing deliberately falls back to the Pacer panel.
extern "C" void PacerNotificationAccess(int,void (*status)(int)) {status(2);}
extern "C" void PacerPostGuardNotice(void (*failed)(int)) {failed(2);}
static HANDLE request;
extern "C" uint32_t PacerHoldIdle() {
    REASON_CONTEXT reason{};
    reason.Version=POWER_REQUEST_CONTEXT_VERSION;
    reason.Flags=POWER_REQUEST_CONTEXT_SIMPLE_STRING;
    reason.Reason.SimpleReasonString=const_cast<wchar_t*>(L"Codex Pacer: scheduled work");
    request=PowerCreateRequest(&reason);
    if(request==INVALID_HANDLE_VALUE) return 0;
    if(PowerSetRequest(request,PowerRequestSystemRequired)) return 1;
    CloseHandle(request); return 0;
}
extern "C" void PacerReleaseIdle(uint32_t) {
    PowerClearRequest(request,PowerRequestSystemRequired); CloseHandle(request);
}
extern "C" int PacerIdleEnabled(int fixture) {return get(appKey,fixture?L"DemoIdle":L"Idle",1)!=0;}
extern "C" void PacerSaveIdle(int fixture,int on) {put(appKey,fixture?L"DemoIdle":L"Idle",on);}
