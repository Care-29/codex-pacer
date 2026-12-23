// Pacer AX Lab. The live Codex path only reads control metadata.
// Writes in --fixture are restricted to this process's own in-memory AppKit controls.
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

func inspect() -> [String: Any] {
    let trusted = AXIsProcessTrusted()
    let apps = NSRunningApplication.runningApplications(withBundleIdentifier: "com.openai.codex")
    var report: [String: Any] = ["trusted": trusted, "instances": apps.count, "selection": "manual"]
    guard apps.count == 1, let app = apps.first else { return report }
    let front = NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier
    report["frontmost"] = front
    guard trusted && front else { return report }
    let ax = AXUIElementCreateApplication(app.processIdentifier)
    AXUIElementSetMessagingTimeout(ax, 0.5)
    guard let win = window(ax) else { return report }
    let initial = threadID(win)
    var queue = [win], cursor = 0, writable = 0, send = 0, stop = 0, editors = 0
    let deadline = ProcessInfo.processInfo.systemUptime + 6
    var truncated = false
    while cursor < queue.count && ProcessInfo.processInfo.systemUptime < deadline {
        let node = queue[cursor]
        cursor += 1
        let role = attribute(node, "AXRole") as? String
        if role == "AXTextArea" || role == "AXTextField" {
            editors += 1
            var enabled = DarwinBoolean(false)
            if AXUIElementIsAttributeSettable(node, "AXValue" as CFString, &enabled) == .success,
               enabled.boolValue { writable += 1 }
        } else if role == "AXButton" {
            let labels = ["AXTitle", "AXDescription", "AXHelp"].compactMap { attribute(node, $0) as? String }
            let intents = Set(labels.compactMap(intent))
            var actions: CFArray?
            if intents.count == 1,
               AXUIElementCopyActionNames(node, &actions) == .success,
               (actions as? [String])?.contains("AXPress") == true {
                if intents.contains(.send) { send += 1 } else { stop += 1 }
            }
        }
        if let children = attribute(node, "AXChildren") as? [AXUIElement] {
            let room = 2500 - queue.count
            if children.count > room { truncated = true }
            queue.append(contentsOf: children.prefix(room))
        }
    }
    let stable = window(ax).map { CFEqual(win, $0) && initial == threadID($0) } == true &&
        NSWorkspace.shared.frontmostApplication?.processIdentifier == app.processIdentifier
    report["stable"] = stable
    report["partial"] = truncated || cursor != queue.count
    report["visited"] = cursor
    report["editors"] = editors
    report["settable"] = writable
    report["sendButtons"] = send
    report["stopButtons"] = stop
    report["windowTargetCount"] = initial.count
    if stable && initial.count == 1 { report["selection"] = "candidateOnly" }
    return report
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
    precondition(intent("Send message") == .send && intent("停止生成") == .stop)
    precondition(intent("Stop all") == nil && intent("Send feedback") == nil && intent("停止共享") == nil)
    output(["labelsChecked": true])
default:
    output(inspect())
}
