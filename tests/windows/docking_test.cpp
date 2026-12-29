// Standalone unit tests for desktop/native/windows/docking.hpp using synthetic
// rects and window lists. Runs without GUI, Codex, or SSH interactive desktop.
#include "../../desktop/native/windows/docking.hpp"

#include <cassert>
#include <cstdio>

using namespace pacer_dock;

static void test_docked_and_anchor_roundtrip() {
    const Rect host{100, 80, 1300, 880};
    const unsigned dpis[] = {96, 120, 144, 192};
    for (unsigned dpi : dpis) {
        const int w = scalePx(310, dpi);
        const int h = scalePx(42, dpi);

        // Top-center default anchor
        const Rect topCenter = dockedRect(host, w, h, Anchor{1, 0.5, 0, 0}, dpi);
        assert(topCenter.top == host.top);
        assert(topCenter.left == host.left + static_cast<int>(std::llround(0.5 * (host.width() - w))));

        // Bottom-right anchor
        const Rect bottomRight = dockedRect(host, w, h, Anchor{3, 1.0, 0, 0}, dpi);
        assert(bottomRight.bottom == host.bottom);
        assert(bottomRight.right == host.right);

        // Arbitrary position outside the host preserves exact residual offset
        const Rect outside{host.left - 45, host.top + 123, host.left - 45 + w, host.top + 123 + h};
        const Anchor a = anchorForBar(host, outside, 1, dpi);
        assert(a.ratio == 0.0);
        const Rect restored = dockedRect(host, w, h, a, dpi);
        assert(std::abs(restored.left - outside.left) <= 1);
        assert(std::abs(restored.top - outside.top) <= 1);

        // Bar wider than host clamps ratio to 0.5 and retains offsetX
        const Rect narrowHost{200, 100, 350, 500};
        const Rect wideBar{180, 112, 180 + w, 112 + h};
        const Anchor wa = anchorForBar(narrowHost, wideBar, 1, dpi);
        assert(wa.ratio == 0.5);
        const Rect wrestored = dockedRect(narrowHost, w, h, wa, dpi);
        assert(std::abs(wrestored.left - wideBar.left) <= 1);
        assert(std::abs(wrestored.top - wideBar.top) <= 1);
    }
}

static void test_nearest_and_inner_snap() {
    const Rect host{100, 100, 1100, 700};

    // Near top edge inside horizontal span
    const Rect nearTop{400, 112, 710, 154};
    const Anchor topA = nearestEdge(host, nearTop, 22);
    assert(topA.edge == 1);
    assert(topA.offsetY == 12);

    // Near bottom edge inside horizontal span
    const Rect nearBottom{400, 646, 710, 688};
    const Anchor botA = nearestEdge(host, nearBottom, 22);
    assert(botA.edge == 3);
    assert(botA.offsetY == -12);

    // Too far vertically
    const Rect middle{400, 300, 710, 342};
    assert(nearestEdge(host, middle, 22).edge == 0);

    // Outside horizontal span
    const Rect overhang{80, 100, 390, 142};
    assert(nearestEdge(host, overhang, 22).edge == 0);

    // Inner snap hysteresis at top edge
    int dy = 0;
    const Rect withinSnap{400, 116, 710, 158};
    assert(innerEdgeSnap(host, withinSnap, &dy, 0, 18, 20) == 1);
    assert(dy == -16);

    const Rect inHysteresis{400, 119, 710, 161};
    assert(innerEdgeSnap(host, inHysteresis, &dy, 0, 18, 20) == 0);
    assert(innerEdgeSnap(host, inHysteresis, &dy, 1, 18, 20) == 1);
    assert(dy == -19);

    const Rect pastUnsnap{400, 121, 710, 163};
    assert(innerEdgeSnap(host, pastUnsnap, &dy, 1, 18, 20) == 0);
    assert(dy == 0);

    // Inner snap at bottom edge
    const Rect nearBottomInner{400, 644, 710, 686};
    assert(innerEdgeSnap(host, nearBottomInner, &dy, 0, 18, 20) == 3);
    assert(dy == 14);
}

static void test_multi_monitor_usable_host_and_constrain() {
    // Secondary monitor on the left uses negative coordinates
    const Rect monitors[] = {
        Rect{-1920, 0, 0, 1040},
        Rect{0, 0, 1920, 1040},
    };
    const Rect hostOnLeft{-1400, 100, -100, 900};
    const Rect usable = usableHost(hostOnLeft, monitors, 2);
    assert(usable.same(hostOnLeft));

    // Spanning monitor picks side with larger intersection area
    const Rect spanning{-100, 50, 1100, 900};
    const Rect usableSpan = usableHost(spanning, monitors, 2);
    assert(usableSpan.same(Rect{0, 50, 1100, 900}));

    // Constrain handles both normal and oversized rects
    const Rect offLeft{-2100, -50, -1790, -8};
    assert(constrainRect(offLeft, monitors[0]).same(Rect{-1920, 0, -1610, 42}));
    const Rect tiny{0, 0, 200, 30};
    const Rect oversized{-50, -20, 350, 40};
    assert(constrainRect(oversized, tiny).same(Rect{0, 0, 400, 60}));
}

static void test_choose_workspace() {
    const WindowCandidate rows[] = {
        // Small notification window at the front must be ignored
        WindowCandidate{1, Rect{1000, 700, 1332, 932}},
        // Real Codex workspace
        WindowCandidate{2, Rect{100, 100, 1300, 900}},
        // Secondary slightly smaller workspace behind it
        WindowCandidate{3, Rect{120, 120, 1100, 800}},
    };
    const WindowCandidate picked = chooseWorkspace(rows, 3, 416, 260);
    assert(picked.handle == 2);

    // Transient preview dwarfed by the real workspace (>2x area) picks largest
    const WindowCandidate withPreview[] = {
        WindowCandidate{10, Rect{100, 100, 540, 390}},  // area 127600
        WindowCandidate{11, Rect{0, 0, 1280, 800}},     // area 1024000
    };
    assert(chooseWorkspace(withPreview, 2, 416, 260).handle == 11);

    // No qualifying windows returns empty candidate
    const WindowCandidate tooSmall[] = {
        WindowCandidate{20, Rect{0, 0, 300, 200}},
    };
    assert(chooseWorkspace(tooSmall, 1, 416, 260).handle == 0);
}

static void test_z_order_decisions() {
    const uintptr_t HOST = 100;
    const uintptr_t BAR = 200;
    const uintptr_t CHROME = 300;
    const uintptr_t TOPMOST = 400;
    const uintptr_t HIDDEN = 500;

    // Bar directly above host: no reorder needed
    const OrderEntry alreadyOk[] = {
        {TOPMOST, {0, 0, 200, 200}, true, true, false},
        {BAR, {400, 100, 710, 142}, true, false, false},
        {HOST, {100, 100, 1200, 800}, true, false, false},
    };
    assert(!chooseInsertAfter(alreadyOk, 3, HOST, BAR).needsReorder);

    // Bar behind host: raise right above host (behind Chrome)
    const OrderEntry behindHost[] = {
        {CHROME, {0, 0, 1400, 900}, true, false, false},
        {HOST, {100, 100, 1200, 800}, true, false, false},
        {BAR, {400, 100, 710, 142}, true, false, false},
    };
    const OrderDecision d1 = chooseInsertAfter(behindHost, 3, HOST, BAR);
    assert(d1.needsReorder);
    assert(d1.insertAfter == CHROME);

    // Chrome obscures host while bar floats above Chrome: drop bar behind Chrome
    const OrderEntry barAboveChrome[] = {
        {BAR, {400, 100, 710, 142}, true, false, false},
        {CHROME, {300, 50, 900, 500}, true, false, false},
        {HOST, {100, 100, 1200, 800}, true, false, false},
    };
    const OrderDecision d2 = chooseInsertAfter(barAboveChrome, 3, HOST, BAR);
    assert(d2.needsReorder);
    assert(d2.insertAfter == CHROME);

    // Non-overlapping or invisible helper between bar and host: no churn
    const OrderEntry harmlessHelper[] = {
        {BAR, {400, 100, 710, 142}, true, false, false},
        {HIDDEN, {300, 50, 900, 500}, false, false, false},
        {CHROME, {0, 0, 200, 200}, true, false, false},
        {HOST, {100, 100, 1200, 800}, true, false, false},
    };
    assert(!chooseInsertAfter(harmlessHelper, 4, HOST, BAR).needsReorder);

    // Host is frontmost non-topmost below a topmost overlay: demote bar to HWND_TOP (0)
    const OrderEntry demoteTopmost[] = {
        {TOPMOST, {0, 0, 200, 200}, true, true, false},
        {BAR, {400, 100, 710, 142}, true, true, false},
        {HOST, {100, 100, 1200, 800}, true, false, false},
    };
    const OrderDecision d3 = chooseInsertAfter(demoteTopmost, 3, HOST, BAR);
    assert(d3.needsReorder);
    assert(d3.insertAfter == 0);
}

static void test_detach_and_reattach_preserves_position() {
    const Rect host{100, 80, 1300, 880};
    const unsigned dpi = 96;
    const Rect bar{420, 620, 730, 662};

    // Reattaching in the bottom half picks bottom edge and keeps exact position
    const int edge = pickVerticalEdge(bar, host, Rect{0, 0, 1920, 1040});
    assert(edge == 3);
    const Anchor a = anchorForBar(host, bar, edge, dpi);
    assert(dockedRect(host, bar.width(), bar.height(), a, dpi).same(bar));

    // When Codex moves by (+50, -30), the bar moves by the exact same delta
    const Rect movedHost{150, 50, 1350, 850};
    const Rect followed = dockedRect(movedHost, bar.width(), bar.height(), a, dpi);
    assert(followed.same(Rect{470, 590, 780, 632}));
}

static void test_expanded_dropdown_layout() {
    const Rect screen{0, 0, 1920, 1040};
    const Rect host{100, 60, 1300, 900};

    // Top-docked narrow bar expands downward, widening bar and panel together.
    const Rect topBar{580, 60, 818, 102};
    const ExpandedLayout down = computeExpandedLayout(topBar, 430, 560, 420, 4, host, screen, 1);
    assert(!down.expandUp);
    assert(down.bar.width() == 430);
    assert(down.panel.width() == 430);
    assert(down.bar.left == down.panel.left);
    assert(down.bar.right == down.panel.right);
    assert(down.panel.top == down.bar.bottom + 4);
    assert(down.panel.height() == 560);

    // Bottom-docked bar opens upward above the bar.
    const Rect botBar{550, 858, 860, 900};
    const ExpandedLayout up = computeExpandedLayout(botBar, 430, 560, 420, 4, host, screen, 3);
    assert(up.expandUp);
    assert(up.bar.bottom == 900);
    assert(up.panel.bottom == up.bar.top - 4);
    assert(up.panel.top >= screen.top);

    // Detached bar near right and bottom edge shifts left and flips upward.
    const Rect cornerBar{1700, 960, 1910, 1002};
    const ExpandedLayout corner = computeExpandedLayout(cornerBar, 430, 560, 420, 4, Rect{}, screen, 0);
    assert(corner.expandUp);
    assert(corner.bar.right <= screen.right);
    assert(corner.panel.right == corner.bar.right);
    assert(corner.panel.top >= screen.top);
    assert(corner.panel.bottom == corner.bar.top - 4);

    // Very short screen clamps dropdown height cleanly without overlapping bar.
    const Rect shortScreen{0, 0, 800, 300};
    const Rect shortBar{200, 10, 510, 52};
    const ExpandedLayout clamped = computeExpandedLayout(shortBar, 430, 560, 420, 4, shortScreen, shortScreen, 1);
    assert(!clamped.expandUp);
    assert(clamped.panel.top == clamped.bar.bottom + 4);
    assert(clamped.panel.bottom <= shortScreen.bottom);
    assert(clamped.panel.height() == 300 - 42 - 4);
}

static void test_dropdown_focus() {
    for (bool pinned : {false, true}) {
        DropdownFocus focus{};
        // Pacer -> unrelated application -> Codex, including a missed event.
        assert(!focus.update(false, true, false, pinned, true, false));
        assert(focus.update(true, true, false, pinned, true, false));
        assert(!focus.update(true, false, false, pinned, true, false));
        assert(!focus.update(false, false, false, pinned, true, false));
        assert(focus.update(true, false, false, pinned, true, false));
        // An editor, a folded bar and another application's activation are safe.
        assert(!focus.update(true, true, false, pinned, true, true));
        assert(!focus.update(true, true, false, pinned, false, false));
        assert(!focus.update(false, true, false, pinned, true, false));
        assert(focus.update(false, false, true, pinned, true, false) == !pinned);
        assert(!focus.update(false, false, true, pinned, true, true));
    }
}

static void test_idle_ring_and_morph_helpers() {
    const Rect screen{0, 0, 1920, 1040};
    const Rect bar{400, 100, 710, 142};

    const Rect ringDown = miniFrameForBar(bar, screen, 54, false);
    assert(ringDown.same(Rect{400, 100, 454, 154}));

    const Rect ringUp = miniFrameForBar(bar, screen, 54, true);
    assert(ringUp.same(Rect{400, 88, 454, 142}));

    const Rect topBar{400, 0, 710, 42};
    const Rect clampedUp = miniFrameForBar(topBar, screen, 54, true);
    assert(clampedUp.top == 0 && clampedUp.bottom == 54);

    assert(softStep(0.0) == 0.0);
    assert(softStep(1.0) == 1.0);
    assert(std::abs(softStep(0.5) - 0.5) < 1e-9);
    assert(mixRect(bar, ringDown, 0.0).same(bar));
    assert(mixRect(bar, ringDown, 1.0).same(ringDown));

    assert(clampCustomWidth(0) == 416);
    assert(clampCustomWidth(200) == 360);
    assert(clampCustomWidth(1400) == 960);
    assert(clampCustomHeight(0) == 560);
    assert(clampCustomHeight(100) == 340);
    assert(clampCustomHeight(2000) == 1200);

    // Standard bar (416px) and default dropdown (416px) share exact geometry: no width jump.
    const Rect stdBar{500, 60, 916, 102};
    const ExpandedLayout stdEx = computeExpandedLayout(stdBar, clampCustomWidth(0), 560, 340, 4, screen, screen, 1);
    assert(stdEx.bar.same(stdBar));
    assert(stdEx.panel.left == stdBar.left && stdEx.panel.right == stdBar.right);
}

int main() {
    test_dropdown_focus();
    test_docked_and_anchor_roundtrip();
    test_nearest_and_inner_snap();
    test_multi_monitor_usable_host_and_constrain();
    test_choose_workspace();
    test_z_order_decisions();
    test_detach_and_reattach_preserves_position();
    test_expanded_dropdown_layout();
    test_idle_ring_and_morph_helpers();
    std::printf("windows docking tests passed\n");
    return 0;
}
