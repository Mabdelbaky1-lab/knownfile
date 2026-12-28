// Opens one address in Safari's engine, without showing a window, and waits until the page calls itself "done".
import WebKit
import AppKit
let app = NSApplication.shared; app.setActivationPolicy(.prohibited)
let web = WKWebView(frame: NSRect(x: 0, y: 0, width: 1500, height: 1000), configuration: { let c = WKWebViewConfiguration(); c.websiteDataStore = .nonPersistent(); return c }())
let win = NSWindow(contentRect: web.frame, styleMask: [.borderless], backing: .buffered, defer: false); win.contentView = web
web.load(URLRequest(url: URL(string: CommandLine.arguments[1])!))
Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { _ in if web.title == "done" { exit(0) } }
DispatchQueue.main.asyncAfter(deadline: .now() + 195) { print("too slow"); exit(1) }
app.run()
