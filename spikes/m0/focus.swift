// macOS read-only diagnostic. No prompts, window activation or simulated input.
import AppKit
import ApplicationServices

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success
        else { return nil }
    return value
}

// Treat only an explicit, stable thread URL as a candidate, never a window title.
func candidate(_ url: URL) -> UUID? {
    guard url.scheme == "codex", url.host == "threads", url.user == nil,
          url.password == nil, url.port == nil, url.query == nil, url.fragment == nil,
          url.pathComponents.count == 2 else { return nil }
    return UUID(uuidString: url.lastPathComponent)
}

func windowOf(_ app: AXUIElement) -> AXUIElement? {
    guard let window = attribute(app, "AXFocusedWindow"),
          CFGetTypeID(window) == AXUIElementGetTypeID() else { return nil }
    return (window as! AXUIElement)
}

func sample() -> [String: Any] {
    let workspace = NSWorkspace.shared
    let apps = NSRunningApplication.runningApplications(withBundleIdentifier: "com.openai.codex")
    var result: [String: Any] = ["instances": apps.count, "axTrusted": AXIsProcessTrusted(),
                                "result": "manualSelection"]
    guard apps.count == 1, let app = apps.first else { return result }
    let front = workspace.frontmostApplication?.processIdentifier == app.processIdentifier
    result["frontmost"] = front
    guard front && AXIsProcessTrusted() else { return result }
    let ax = AXUIElementCreateApplication(app.processIdentifier)
    AXUIElementSetMessagingTimeout(ax, 1)
    guard let window = windowOf(ax) else { return result }
    let candidates = Set(["AXDocument", "AXURL"].compactMap { key -> UUID? in
        let value = attribute(window, key)
        if let url = value as? URL { return candidate(url) }
        if let raw = value as? String, let url = URL(string: raw) { return candidate(url) }
        return nil
    })
    result["candidateCount"] = candidates.count
    guard candidates.count == 1, let id = candidates.first, let again = windowOf(ax),
          CFEqual(window, again), workspace.frontmostApplication?.processIdentifier == app.processIdentifier
        else { return result }
    result["result"] = "unverifiedCandidate"
    if let expected = ProcessInfo.processInfo.environment["CODEX_THREAD_ID"] {
        result["matchesExecutionContext"] = UUID(uuidString: expected) == id
    }
    return result
}

if CommandLine.arguments.contains("--self-test") {
    let id = UUID()
    let base = "codex://threads/" + id.uuidString
    precondition(candidate(URL(string: base)!) == id)
    for invalid in [base + "?view=review", base + "/other", "codex://settings",
                    "codex://threads/unknown", "https://threads/" + id.uuidString] {
        precondition(candidate(URL(string: invalid)!) == nil)
    }
    print("URL shape checks passed")
} else {
    let data = try JSONSerialization.data(withJSONObject: sample(), options: [.sortedKeys])
    print(String(decoding: data, as: UTF8.self))
}
