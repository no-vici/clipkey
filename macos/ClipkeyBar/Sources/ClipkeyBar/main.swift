import AppKit
import Foundation

struct ClipItemSummary: Decodable {
    let id: Int64
    let content_type: String
    let text_content: String?
    let blob_len: Int
    let is_pinned: Bool
}

enum IpcResponse: Decodable {
    case Items([ClipItemSummary])
    case Pinned(Bool)
    case Ok
    case Error(String)

    private enum CodingKeys: String, CodingKey {
        case Items, Pinned, Ok, Error
    }

    init(from decoder: Decoder) throws {
        if let container = try? decoder.singleValueContainer(),
           let str = try? container.decode(String.self), str == "Ok" {
            self = .Ok
            return
        }
        let container = try decoder.container(keyedBy: CodingKeys.self)
        if let items = try container.decodeIfPresent([ClipItemSummary].self, forKey: .Items) {
            self = .Items(items)
        } else if let pinned = try container.decodeIfPresent(Bool.self, forKey: .Pinned) {
            self = .Pinned(pinned)
        } else if let err = try container.decodeIfPresent(String.self, forKey: .Error) {
            self = .Error(err)
        } else {
            self = .Ok
        }
    }
}

final class SocketClient {
    static let socketPath = "/tmp/clipkey.sock"

    static func send(_ jsonLine: String) -> IpcResponse? {
        let fd = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fd >= 0 else { return nil }
        defer { close(fd) }

        var addr = sockaddr_un()
        addr.sun_family = sa_family_t(AF_UNIX)
        let pathBytes = socketPath.utf8CString
        guard pathBytes.count <= MemoryLayout.size(ofValue: addr.sun_path) else { return nil }
        withUnsafeMutablePointer(to: &addr.sun_path) { ptr in
            ptr.withMemoryRebound(to: CChar.self, capacity: pathBytes.count) { dst in
                for (i, b) in pathBytes.enumerated() { dst[i] = b }
            }
        }

        let len = socklen_t(MemoryLayout<sockaddr_un>.size)
        let res = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(fd, $0, len)
            }
        }
        guard res == 0 else { return nil }

        let msg = jsonLine + "\n"
        _ = msg.withCString { Darwin.write(fd, $0, strlen($0)) }

        var buffer = [UInt8](repeating: 0, count: 65536)
        var data = Data()
        while true {
            let n = Darwin.read(fd, &buffer, buffer.count)
            if n <= 0 { break }
            data.append(buffer, count: n)
            if buffer[0..<n].contains(UInt8(ascii: "\n")) { break }
        }
        return try? JSONDecoder().decode(IpcResponse.self, from: data)
    }
}

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private var statusItem: NSStatusItem!
    private let menu = NSMenu()

    func applicationDidFinishLaunching(_ notification: Notification) {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        statusItem.button?.title = "⌘V"
        menu.delegate = self
        statusItem.menu = menu
    }

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        guard case let .Items(items)? = SocketClient.send(#"{"List":{"limit":25}}"#) else {
            menu.addItem(NSMenuItem(title: "Daemon not running", action: nil, keyEquivalent: ""))
            menu.addItem(.separator())
            menu.addItem(NSMenuItem(title: "Quit", action: #selector(quitApp), keyEquivalent: "q"))
            return
        }

        if items.isEmpty {
            menu.addItem(NSMenuItem(title: "(Clipboard empty)", action: nil, keyEquivalent: ""))
        } else {
            for (idx, item) in items.enumerated() {
                let pin = item.is_pinned ? "📌 " : ""
                let label: String
                if item.content_type == "Text" {
                    let firstLine = (item.text_content ?? "")
                        .split(separator: "\n", maxSplits: 1)
                        .first
                        .map(String.init) ?? ""
                    label = "\(idx + 1). \(pin)\(String(firstLine.prefix(50)))"
                } else {
                    label = "\(idx + 1). \(pin)[IMG] (\(item.blob_len) bytes)"
                }
                let mi = NSMenuItem(title: label, action: #selector(selectItem(_:)), keyEquivalent: "")
                mi.representedObject = item.id
                mi.target = self
                menu.addItem(mi)
            }
        }

        menu.addItem(.separator())
        let clearItem = NSMenuItem(title: "Clear Unpinned", action: #selector(clearUnpinned), keyEquivalent: "")
        clearItem.target = self
        menu.addItem(clearItem)
        let quitItem = NSMenuItem(title: "Quit ClipkeyBar", action: #selector(quitApp), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
    }

    @objc private func selectItem(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? Int64 else { return }
        _ = SocketClient.send(#"{"Select":{"id":\#(id)}}"#)
    }

    @objc private func clearUnpinned() {
        _ = SocketClient.send(#""ClearUnpinned""#)
    }

    @objc private func quitApp() {
        NSApp.terminate(nil)
    }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.setActivationPolicy(.accessory)
app.delegate = delegate
app.run()
