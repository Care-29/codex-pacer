// Pure Win32-independent geometry and Z-order helpers for docking the
// Windows quota bar to the verified Codex desktop workspace window.
// Coordinates are physical screen pixels; anchor offsets are 96-DPI logical units.
#pragma once

#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstdint>

namespace pacer_dock {

struct Rect {
    int left = 0;
    int top = 0;
    int right = 0;
    int bottom = 0;

    int width() const { return right > left ? right - left : 0; }
    int height() const { return bottom > top ? bottom - top : 0; }
    int64_t area() const { return static_cast<int64_t>(width()) * static_cast<int64_t>(height()); }
    bool empty() const { return width() <= 0 || height() <= 0; }
    int midX() const { return left + width() / 2; }
    int midY() const { return top + height() / 2; }
    bool same(const Rect& other) const {
        return left == other.left && top == other.top && right == other.right && bottom == other.bottom;
    }
    Rect intersect(const Rect& other) const {
        Rect out{
            std::max(left, other.left),
            std::max(top, other.top),
            std::min(right, other.right),
            std::min(bottom, other.bottom),
        };
        return out.empty() ? Rect{} : out;
    }
    bool intersects(const Rect& other) const {
        return !intersect(other).empty();
    }
};

// edge: 0 = detached (fixed on screen), 1 = top, 3 = bottom.
// offsetX / offsetY are stored in 96-DPI logical pixels so moving between
// monitors with different scaling factors does not drift the anchor.
struct Anchor {
    int edge = 1;
    double ratio = 0.5;
    int offsetX = 0;
    int offsetY = 0;
};

struct WindowCandidate {
    uintptr_t handle = 0;
    Rect frame{};
};

struct OrderEntry {
    uintptr_t handle = 0;
    Rect frame{};
    bool visible = false;
    bool topmost = false;
    bool cloaked = false;
};

struct OrderDecision {
    bool needsReorder = false;
    // Handle to pass as hwndInsertAfter to SetWindowPos (0 means HWND_TOP).
    uintptr_t insertAfter = 0;
};

// Events can be delayed or missed during a drag. Polling observes the same
// transitions, without repeatedly collapsing an editor while Codex is active.
struct DropdownFocus {
    bool hostActive = false;

    bool update(bool active, bool foregroundEvent, bool lostWindow, bool pinned,
                bool expanded, bool editing) {
        const bool returned = active && (foregroundEvent || !hostActive);
        hostActive = active;
        return expanded && !editing && (returned || (lostWindow && !pinned));
    }
};

struct ExpandedLayout {
    Rect bar{};
    Rect panel{};
    bool expandUp = false;
};

inline double unit(double x) {
    if (!std::isfinite(x)) return 0.5;
    return std::max(0.0, std::min(1.0, x));
}

inline int scalePx(int logical, unsigned dpi) {
    if (dpi == 0) dpi = 96;
    const double scaled = (static_cast<double>(logical) * static_cast<double>(dpi)) / 96.0;
    return static_cast<int>(std::llround(scaled));
}

inline int toLogical(int px, unsigned dpi) {
    if (dpi == 0) dpi = 96;
    const double logical = (static_cast<double>(px) * 96.0) / static_cast<double>(dpi);
    return static_cast<int>(std::llround(logical));
}

inline Rect constrainRect(Rect f, Rect bounds) {
    if (bounds.empty()) return f;
    const int w = f.width();
    const int h = f.height();
    int x = f.left;
    int y = f.top;
    if (w >= bounds.width()) {
        x = bounds.left;
    } else {
        x = std::max(bounds.left, std::min(x, bounds.right - w));
    }
    if (h >= bounds.height()) {
        y = bounds.top;
    } else {
        y = std::max(bounds.top, std::min(y, bounds.bottom - h));
    }
    return Rect{x, y, x + w, y + h};
}

// Match the monitor work area containing the largest portion of the host window.
inline Rect usableHost(Rect host, const Rect* workAreas, size_t count) {
    if (host.empty() || !workAreas || count == 0) return Rect{};
    Rect best{};
    int64_t bestArea = 0;
    for (size_t i = 0; i < count; ++i) {
        const Rect part = host.intersect(workAreas[i]);
        const int64_t area = part.area();
        if (area > bestArea) {
            bestArea = area;
            best = part;
        }
    }
    return best;
}

inline Rect dockedRect(Rect host, int w, int h, Anchor a, unsigned dpi) {
    const int dx = std::max(0, host.width() - w);
    const double rx = unit(a.ratio) * static_cast<double>(dx);
    const int x = host.left + static_cast<int>(std::llround(rx)) + scalePx(a.offsetX, dpi);
    const int baseY = (a.edge == 3) ? (host.bottom - h) : host.top;
    const int y = baseY + scalePx(a.offsetY, dpi);
    return Rect{x, y, x + w, y + h};
}

// Preserve the exact visible bar position relative to the host, including
// positions outside the host frame or bars wider than horizontal travel.
inline Anchor anchorForBar(Rect host, Rect bar, int edge, unsigned dpi) {
    const int normalizedEdge = (edge == 3) ? 3 : 1;
    const int travel = std::max(0, host.width() - bar.width());
    const double ratio = (travel > 0)
        ? unit(static_cast<double>(bar.left - host.left) / static_cast<double>(travel))
        : 0.5;
    Anchor a{normalizedEdge, ratio, 0, 0};
    const Rect predicted = dockedRect(host, bar.width(), bar.height(), a, dpi);
    a.offsetX = toLogical(bar.left - predicted.left, dpi);
    a.offsetY = toLogical(bar.top - predicted.top, dpi);
    return a;
}

// Choose a nearby magnetic edge only; does not change the user's follow toggle.
inline Anchor nearestEdge(Rect host, Rect bar, int edgeRangePx) {
    if (host.empty() || bar.left < host.left || bar.right > host.right) {
        return Anchor{0, 0.5, 0, 0};
    }
    const int topGap = bar.top - host.top;
    const int bottomGap = bar.bottom - host.bottom;
    const bool atTop = std::abs(topGap) <= std::abs(bottomGap);
    const int offsetPx = atTop ? topGap : bottomGap;
    if (std::abs(offsetPx) > edgeRangePx) {
        return Anchor{0, 0.5, 0, 0};
    }
    const int travel = host.width() - bar.width();
    const double ratio = (travel > 0)
        ? unit(static_cast<double>(bar.left - host.left) / static_cast<double>(travel))
        : 0.5;
    return Anchor{atTop ? 1 : 3, ratio, 0, offsetPx};
}

// Inner top/bottom magnetic snap with hysteresis during active dragging.
// Returns 1 (top), 3 (bottom), or 0 (unsnapped), and sets *deltaY adjustment.
inline int innerEdgeSnap(
    Rect host,
    Rect rawBar,
    int* deltaY,
    int currentSnapEdge,
    int snapRangePx,
    int unsnapRangePx
) {
    if (deltaY) *deltaY = 0;
    if (host.empty() || rawBar.left < host.left || rawBar.right > host.right) return 0;

    const int topLimit = (currentSnapEdge == 1) ? unsnapRangePx : snapRangePx;
    const int topGap = rawBar.top - host.top;
    if (topGap >= 0 && topGap <= topLimit) {
        if (deltaY) *deltaY = -topGap;
        return 1;
    }

    const int bottomLimit = (currentSnapEdge == 3) ? unsnapRangePx : snapRangePx;
    const int bottomGap = host.bottom - rawBar.bottom;
    if (bottomGap >= 0 && bottomGap <= bottomLimit) {
        if (deltaY) *deltaY = bottomGap;
        return 3;
    }

    return 0;
}

inline int pickVerticalEdge(Rect bar, Rect host, Rect screenWork) {
    const Rect ref = host.empty() ? screenWork : host;
    if (ref.empty()) return 1;
    return bar.midY() > ref.midY() ? 3 : 1;
}

// Pick the workspace window from top-level candidates listed front-to-back.
// Ignore transient notifications/popups smaller than minW x minH. Prefer the
// frontmost workspace unless another candidate has more than 2x the area.
inline WindowCandidate chooseWorkspace(
    const WindowCandidate* rows,
    size_t count,
    int minW,
    int minH
) {
    WindowCandidate front{};
    WindowCandidate largest{};
    if (!rows || count == 0) return front;
    for (size_t i = 0; i < count; ++i) {
        const Rect& r = rows[i].frame;
        if (rows[i].handle == 0 || r.width() < minW || r.height() < minH) continue;
        if (front.handle == 0) front = rows[i];
        if (r.area() > largest.frame.area()) largest = rows[i];
    }
    if (front.handle == 0) return WindowCandidate{};
    const bool useLargest = front.frame.area() * 2 < largest.frame.area();
    return useLargest ? largest : front;
}

// Decide whether `bar` needs Z-order adjustment to stay directly above `host`
// in the non-topmost band without covering foreground windows that obscure `host`.
// `rows` must be ordered front-to-back (matching EnumWindows / GetWindow GW_HWNDNEXT).
inline OrderDecision chooseInsertAfter(
    const OrderEntry* rows,
    size_t count,
    uintptr_t host,
    uintptr_t bar
) {
    OrderDecision out{};
    if (!rows || count == 0 || host == 0 || bar == 0) return out;

    size_t hostIdx = count;
    size_t barIdx = count;
    bool barTopmost = false;
    Rect barFrame{};
    for (size_t i = 0; i < count; ++i) {
        if (rows[i].handle == host && hostIdx == count) hostIdx = i;
        if (rows[i].handle == bar && barIdx == count) {
            barIdx = i;
            barTopmost = rows[i].topmost;
            barFrame = rows[i].frame;
        }
    }
    if (hostIdx == count || barIdx == count) return out;

    // Walk backwards from host to find the nearest non-topmost window above it
    // (skipping `bar` itself). Placing `bar` immediately after that window keeps
    // `bar` directly above `host` and below any window covering `host`.
    uintptr_t desiredInsertAfter = 0;
    for (size_t i = hostIdx; i > 0; --i) {
        const OrderEntry& e = rows[i - 1];
        if (e.handle == bar || e.topmost) continue;
        desiredInsertAfter = e.handle;
        break;
    }

    if (barTopmost) {
        out.needsReorder = true;
        out.insertAfter = desiredInsertAfter;
        return out;
    }

    // If `bar` is behind `host`, raise it immediately above `host`.
    if (barIdx > hostIdx) {
        out.needsReorder = true;
        out.insertAfter = desiredInsertAfter;
        return out;
    }

    // If `bar` is already above `host`, only drop it down if a visible,
    // non-cloaked window between `bar` and `host` actually overlaps `bar`.
    for (size_t i = barIdx + 1; i < hostIdx; ++i) {
        const OrderEntry& e = rows[i];
        if (!e.visible || e.cloaked || e.topmost) continue;
        if (barFrame.intersects(e.frame)) {
            out.needsReorder = true;
            out.insertAfter = desiredInsertAfter;
            return out;
        }
    }

    return out;
}

// Compute the unified bar + dropdown geometry anchored to `restingBar`.
// Both windows share the same horizontal span (width = expandedW clamped to
// screenWork), separated vertically by `gapPx`. When docked at bottom
// (anchorEdge == 3) or lacking room below while detached, opens upward.
inline ExpandedLayout computeExpandedLayout(
    Rect restingBar,
    int expandedW,
    int expandedH,
    int minPanelH,
    int gapPx,
    Rect hostWork,
    Rect screenWork,
    int anchorEdge
) {
    ExpandedLayout out{};
    const int barH = restingBar.height();
    const int gap = std::max(0, gapPx);
    if (screenWork.empty()) {
        out.bar = Rect{restingBar.left, restingBar.top, restingBar.left + expandedW, restingBar.bottom};
        out.panel = Rect{out.bar.left, out.bar.bottom + gap, out.bar.right, out.bar.bottom + gap + expandedH};
        out.expandUp = false;
        return out;
    }

    const int availBelow = std::max(0, screenWork.bottom - (restingBar.bottom + gap));
    const int availAbove = std::max(0, (restingBar.top - gap) - screenWork.top);
    bool up = false;
    if (anchorEdge == 3) {
        up = true;
    } else if (anchorEdge == 1) {
        up = false;
    } else {
        up = pickVerticalEdge(restingBar, hostWork, screenWork) == 3;
    }
    // Flip when the preferred side cannot fit the dropdown and the opposite side has more room.
    if (!up && availBelow < expandedH && availAbove > availBelow && (anchorEdge == 0 || availBelow < minPanelH)) {
        up = true;
    } else if (up && availAbove < expandedH && availBelow > availAbove && (anchorEdge == 0 || availAbove < minPanelH)) {
        up = false;
    }

    const int w = std::min(std::max(expandedW, restingBar.width()), screenWork.width());
    const int maxPanelH = std::max(0, screenWork.height() - barH - gap);
    const int sideAvail = up ? availAbove : availBelow;
    int panelH = std::min(expandedH, maxPanelH);
    if (sideAvail >= minPanelH) {
        panelH = std::min(panelH, sideAvail);
    }
    panelH = std::max(0, panelH);

    int x = restingBar.left;
    if (x + w > screenWork.right) x = screenWork.right - w;
    if (x < screenWork.left) x = screenWork.left;

    int barTop = restingBar.top;
    int panelTop = 0;
    if (!up) {
        const int overflowBottom = (barTop + barH + gap + panelH) - screenWork.bottom;
        if (overflowBottom > 0) barTop -= overflowBottom;
        if (barTop < screenWork.top) barTop = screenWork.top;
        panelTop = barTop + barH + gap;
    } else {
        const int overflowTop = screenWork.top - (barTop - gap - panelH);
        if (overflowTop > 0) barTop += overflowTop;
        if (barTop + barH > screenWork.bottom) barTop = screenWork.bottom - barH;
        panelTop = barTop - gap - panelH;
    }

    out.bar = Rect{x, barTop, x + w, barTop + barH};
    out.panel = Rect{x, panelTop, x + w, panelTop + panelH};
    out.expandUp = up;
    return out;
}

inline double softStep(double p) {
    const double t = unit(p);
    return t * t * (3.0 - 2.0 * t);
}

inline Rect mixRect(Rect a, Rect b, double t) {
    const int l = a.left + static_cast<int>(std::llround((b.left - a.left) * t));
    const int tp = a.top + static_cast<int>(std::llround((b.top - a.top) * t));
    const int r = a.right + static_cast<int>(std::llround((b.right - a.right) * t));
    const int bt = a.bottom + static_cast<int>(std::llround((b.bottom - a.bottom) * t));
    return Rect{l, tp, r, bt};
}

// Compute the circular dual-ring idle capsule rect anchored to the resting bar.
inline Rect miniFrameForBar(Rect bar, Rect screenWork, int diameter, bool alignBottom) {
    const int d = std::max(1, diameter);
    const int top = alignBottom ? (bar.bottom - d) : bar.top;
    const Rect circle{bar.left, top, bar.left + d, top + d};
    return constrainRect(circle, screenWork);
}

inline int clampCustomWidth(int logicalW) {
    if (logicalW <= 0) return 430;
    return std::max(360, std::min(960, logicalW));
}

inline int clampCustomHeight(int logicalH) {
    if (logicalH <= 0) return 560;
    return std::max(340, std::min(1200, logicalH));
}

} // namespace pacer_dock
