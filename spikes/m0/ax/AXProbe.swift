// Pacer AX Lab. Never edits or presses a Codex control.
// --electron can temporarily request Electron's accessibility tree.
import AppKit
import ApplicationServices

func output(_ fields: [String: Any]) {
    let data = try! JSONSerialization.data(withJSONObject: fields, options: [.sortedKeys])
    print(String(decoding: data, as: UTF8.self))
}

func attribute(_ e: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(e, name as CFString, &value) == .success else { return nil }
    return value
}

func window(_ app: AXUIElement) -> AXUIElement? {
    guard let value = attribute(app, "AXFocusedWindow"), CFGetTypeID(value) == AXUIElementGetTypeID()
    else { return nil }
    return (value as! AXUIElement)
}

func threadID(_ element: AXUIElement) -> Set<UUID> {
    Set(["AXURL", "AXDocument"].compactMap { key -> UUID? in
        let raw = attribute(element, key)
        let url = (raw as? URL) ?? (raw as? String).flatMap(URL.init(string:))
        guard let url, url.scheme == "codex", url.host == "threads", url.query == nil,
              url.fragment == nil, url.port == nil, url.user == nil, url.password == nil,
              url.pathComponents.count == 2 else { return nil }
        return UUID(uuidString: url.lastPathComponent)
    })
}

enum Intent { case send, stop }

func intent(_ label: String) -> Intent? {
    switch label.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
    case "send", "send message", "发送", "发送消息": return .send
    case "stop", "stop generating", "stop response", "停止", "停止生成", "停止回复": return .stop
    default: return nil
    }
}

// Do not emit identifiers, paths, DOM strings or text. A sidebar match alone
// says nothing about which conversation owns the visible composer.
func matches(_ value: CFTypeRef?, _ expected: UUID) -> Bool {
    guard let raw = (value as? URL)?.absoluteString ?? (value as? String) else { return false }
    return raw.split(whereSeparator: { "/?#&=:_".contains($0) })
        .contains { UUID(uuidString: String($0)) == expected }
}

func candidate(_ targets: Set<UUID>, expected: UUID?, stable: Bool, complete: Bool) -> Bool {
    guard stable, complete, targets.count == 1 else { return false }
    return expected.map { targets.contains($0) } ?? true
}

func inspect(expected: UUID? = nil, electron: Bool = false) -> [String: Any] {
    let trusted = AXIsProcessTrusted()
    let apps = NSRunningApplication.runningApplications(withBundleIdentifier: "com.openai.codex")
    var report: [String: Any] = ["trusted": trusted, "instances": apps.count, "selection": "manual"]
    guard apps.count == 1, let app = apps.first else { return report }
    let front = NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier
    report["frontmost"] = front
    guard trusted && front else { return report }
    let ax = AXUIElementCreateApplication(app.processIdentifier)
    AXUIElementSetMessagingTimeout(ax, 1)
    var focused = window(ax)
    for _ in 0..<5 where focused == nil {
        Thread.sleep(forTimeInterval: 0.15)
        focused = window(ax)
    }
    let all = attribute(ax, "AXWindows") as? [AXUIElement] ?? []
    report["windows"] = all.count
    report["minimized"] = all.filter { attribute($0, "AXMinimized") as? Bool == true }.count
    report["focused"] = focused != nil
    guard let win = focused, NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier
        else { return report }
    let key = "AXManualAccessibility"
    let previous = attribute(ax, key) as? Bool
    let shouldEnable = electron && expected != nil && previous != true
    report["manualState"] = previous.map { $0 ? "on" : "off" } ?? "unavailable"
    func setTree(_ on: Bool) -> AXError {
        AXUIElementSetAttributeValue(ax, key as CFString, on ? kCFBooleanTrue : kCFBooleanFalse)
    }
    var enabledHere = false
    if shouldEnable {
        let result = setTree(true)
        report["enableResult"] = result.rawValue
        enabledHere = result == .success
        if enabledHere { Thread.sleep(forTimeInterval: 1) }
    }
    func finish() -> [String: Any] {
        if enabledHere {
            report["disableResult"] = setTree(false).rawValue
            report["manualOffConfirmed"] = attribute(ax, key) as? Bool == false
        }
        return report
    }
    guard window(ax).map({ CFEqual(win, $0) }) == true,
          NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier
        else { return finish() }
    let initial = threadID(win)
    var queue = [win], cursor = 0, writable = 0, send = 0, stop = 0, editors = 0
    var webAreas = 0, webTargets = Set<UUID>(), links = 0, enabledButtons = 0
    var webRoutes: [(AXUIElement, Set<UUID>)] = []
    var buttons = 0, webURLs = 0, webUUIDs = 0
    var hits = [String: Int]()
    let deadline = ProcessInfo.processInfo.systemUptime + 12
    var truncated = false
    while cursor < queue.count && ProcessInfo.processInfo.systemUptime < deadline {
        let node = queue[cursor]
        cursor += 1
        let role = attribute(node, "AXRole") as? String
        if role == "AXWebArea" {
            webAreas += 1
            let ids = threadID(node)
            webTargets.formUnion(ids)
            webRoutes.append((node, ids))
            if let raw = attribute(node, "AXURL"),
               let url = (raw as? URL) ?? (raw as? String).flatMap(URL.init(string:)) {
                webURLs += 1
                if url.pathComponents.contains(where: { UUID(uuidString: $0) != nil }) { webUUIDs += 1 }
            }
        }
        if role == "AXLink" { links += 1 }
        if let expected {
            let scope: String
            switch role {
            case "AXWindow": scope = "window"
            case "AXWebArea": scope = "web"
            case "AXLink": scope = "link"
            case "AXTextField", "AXTextArea": scope = "editor"
            default: scope = "other"
            }
            for key in ["AXURL", "AXDocument", "AXIdentifier", "AXDOMIdentifier"]
                where matches(attribute(node, key), expected) {
                hits[scope + key, default: 0] += 1
            }
        }
        if role == "AXTextArea" || role == "AXTextField" {
            editors += 1
            var enabled = DarwinBoolean(false)
            if AXUIElementIsAttributeSettable(node, "AXValue" as CFString, &enabled) == .success,
               enabled.boolValue { writable += 1 }
        } else if role == "AXButton" {
            buttons += 1
            let labels = ["AXTitle", "AXDescription", "AXHelp"].compactMap { attribute(node, $0) as? String }
            let intents = Set(labels.compactMap(intent))
            var actions: CFArray?
            if intents.count == 1,
               AXUIElementCopyActionNames(node, &actions) == .success,
               (actions as? [String])?.contains("AXPress") == true {
                if intents.contains(.send) { send += 1 } else { stop += 1 }
                if attribute(node, "AXEnabled") as? Bool == true { enabledButtons += 1 }
            }
        }
        if let children = attribute(node, "AXChildren") as? [AXUIElement] {
            let room = 2500 - queue.count
            if children.count > room { truncated = true }
            queue.append(contentsOf: children.prefix(room))
        }
    }
    let stable = webRoutes.allSatisfy { threadID($0.0) == $0.1 } &&
        window(ax).map { CFEqual(win, $0) && initial == threadID($0) } == true &&
        NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier
    report["stable"] = stable
    report["partial"] = truncated || cursor != queue.count
    report["visited"] = cursor
    report["editors"] = editors
    report["settable"] = writable
    report["sendButtons"] = send
    report["stopButtons"] = stop
    report["windowTargetCount"] = initial.count
    report["webAreas"] = webAreas
    report["webURLs"] = webURLs
    report["webUUIDs"] = webUUIDs
    report["buttons"] = buttons
    report["webTargetCount"] = webTargets.count
    report["links"] = links
    report["enabledActions"] = enabledButtons
    let targets = initial.union(webTargets)
    if let expected {
        report["metadataMatches"] = hits
        report["routeMatches"] = targets == [expected]
    }
    if candidate(targets, expected: expected, stable: stable, complete: !truncated && cursor == queue.count) {
        report["selection"] = "candidateOnly"
    }
    return finish()
}

final class Controls: NSObject {
    let input = NSTextField(string: "")
    let submit = NSButton(title: "Send", target: nil, action: nil)
    let cancel = NSButton(title: "Stop", target: nil, action: nil)
    var sends = 0, stops = 0, stopRequests = 0
    var current: UUID?
    var expected: UUID?
    @objc func send() {
        guard current == nil, input.stringValue == "synthetic" else { return }
        sends += 1
        current = UUID()
        input.stringValue = ""
    }
    @objc func stop() {
        stopRequests += 1
        guard let id = current, id == expected else { return }
        stops += 1
        current = nil
    }
    func test() {
        let panel = NSPanel(contentRect: NSRect(x: 0, y: 0, width: 300, height: 140),
                            styleMask: [.titled, .nonactivatingPanel], backing: .buffered, defer: false)
        defer { panel.orderOut(nil) }
        input.frame = NSRect(x: 10, y: 80, width: 275, height: 28)
        submit.frame = NSRect(x: 15, y: 20, width: 100, height: 34)
        cancel.frame = NSRect(x: 150, y: 20, width: 100, height: 34)
        [input, submit, cancel].forEach { panel.contentView?.addSubview($0) }
        panel.alphaValue = 0
        panel.ignoresMouseEvents = true
        panel.orderFrontRegardless()
        submit.target = self
        submit.action = #selector(send)
        cancel.target = self
        cancel.action = #selector(stop)
        // Request actions through the same AX client calls used for an external window.
        let app = AXUIElementCreateApplication(getpid())
        let roots = attribute(app, "AXWindows") as? [AXUIElement] ?? []
        var nodes = roots
        var fields: [AXUIElement] = []
        var buttons: [Intent: AXUIElement] = [:]
        var n = 0
        while n < nodes.count && n < 128 {
            let node = nodes[n]
            n += 1
            let role = attribute(node, "AXRole") as? String
            if role == "AXTextField" { fields.append(node) }
            if role == "AXButton", let title = attribute(node, "AXTitle") as? String, let action = intent(title) {
                buttons[action] = node
            }
            nodes += attribute(node, "AXChildren") as? [AXUIElement] ?? []
        }
        guard fields.count == 1, let send = buttons[.send], let stop = buttons[.stop] else {
            output(["nodes": n, "fields": fields.count, "buttons": buttons.count,
                    "trusted": AXIsProcessTrusted(), "fixture": "unavailable"])
            exit(2)
        }
        func press(_ element: AXUIElement) -> Bool {
            let ok = AXUIElementPerformAction(element, "AXPress" as CFString) == .success
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.2))
            return ok
        }
        let wrote = AXUIElementSetAttributeValue(fields[0], "AXValue" as CFString,
                    "synthetic" as CFString) == .success && input.stringValue == "synthetic"
        let pressed = press(send)
        let started = current != nil && sends == 1
        func stopIfCurrent() -> Bool {
            guard let id = current, id == expected else { return false }
            return press(stop)
        }
        expected = UUID()
        let staleBlocked = !stopIfCurrent() && current != nil && stopRequests == 0
        expected = current
        let stopped = stopIfCurrent()
        let finished = current == nil && stops == 1 && stopRequests == 1
        output(["wrote": wrote, "pressed": pressed, "started": started, "staleBlocked": staleBlocked,
                "stopped": stopped, "finished": finished])
        if !(wrote && pressed && started && staleBlocked && stopped && finished) { exit(1) }
    }
}

switch CommandLine.arguments.dropFirst().first {
case "--fixture":
    NSApplication.shared.setActivationPolicy(.accessory)
    NSApplication.shared.finishLaunching()
    let fixture = Controls()
    withExtendedLifetime(fixture) { fixture.test() }
case "--request":
    let key = kAXTrustedCheckOptionPrompt.takeUnretainedValue() as String
    let trusted = AXIsProcessTrustedWithOptions([key: true] as CFDictionary)
    output(["trustedAtRequest": trusted])
case "--self-test":
    let sample = UUID()
    precondition(matches("codex://threads/\(sample)" as CFString, sample))
    precondition(!matches("prefix\(sample)" as CFString, sample))
    precondition(!matches(nil, sample))
    precondition(candidate([sample], expected: sample, stable: true, complete: true))
    precondition(!candidate([], expected: sample, stable: true, complete: true))
    precondition(!candidate([sample, UUID()], expected: sample, stable: true, complete: true))
    precondition(!candidate([UUID()], expected: sample, stable: true, complete: true))
    precondition(!candidate([sample], expected: sample, stable: false, complete: true))
    precondition(!candidate([sample], expected: sample, stable: true, complete: false))
    precondition(intent("Send message") == .send && intent("停止生成") == .stop)
    precondition(intent("Stop all") == nil && intent("Send feedback") == nil && intent("停止共享") == nil)
    output(["labelsChecked": true, "targetChecks": true])
case "--compare", "--electron":
    guard let line = readLine(), let target = UUID(uuidString: line) else {
        output(["invalidTarget": true])
        exit(2)
    }
    output(inspect(expected: target, electron: CommandLine.arguments[1] == "--electron"))
default:
    output(inspect())
}
