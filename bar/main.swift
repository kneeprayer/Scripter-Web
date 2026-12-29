import Cocoa

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private var statusItem: NSStatusItem!
    private var menu: NSMenu!
    private var statusMenuItem: NSMenuItem!
    private var toggleMenuItem: NSMenuItem!
    private var openMenuItem: NSMenuItem!
    private var timer: Timer?

    private var isRunning = false
    private var isBusy = false
    private var busyLabel = ""
    private let port: Int = {
        let envPath = (NSHomeDirectory() as NSString).appendingPathComponent("local_llm/.scripter-web/install.env")
        if let text = try? String(contentsOfFile: envPath, encoding: .utf8) {
            for line in text.split(separator: "\n") {
                let trimmed = line.trimmingCharacters(in: .whitespaces)
                if trimmed.hasPrefix("SCRIPTER_PORT="),
                   let val = Int(trimmed.dropFirst("SCRIPTER_PORT=".count).trimmingCharacters(in: CharacterSet(charactersIn: "\"' "))) {
                    return val
                }
            }
        }
        return 3100
    }()

    private var scriptPath: String {
        (NSHomeDirectory() as NSString).appendingPathComponent("local_llm/scripter-web/scripter-web")
    }

    private var logPath: String {
        (NSHomeDirectory() as NSString).appendingPathComponent("local_llm/scripter-web/logs/scripter-web.log")
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        menu = NSMenu()
        menu.delegate = self

        statusMenuItem = NSMenuItem(title: "Scripter Web — 확인 중…", action: nil, keyEquivalent: "")
        statusMenuItem.isEnabled = false
        menu.addItem(statusMenuItem)

        toggleMenuItem = NSMenuItem(title: "켜기", action: #selector(togglePower), keyEquivalent: "")
        toggleMenuItem.target = self
        menu.addItem(toggleMenuItem)

        openMenuItem = NSMenuItem(title: "브라우저에서 열기", action: #selector(openPage), keyEquivalent: "")
        openMenuItem.target = self
        menu.addItem(openMenuItem)

        menu.addItem(NSMenuItem.separator())

        let logsItem = NSMenuItem(title: "로그 보기", action: #selector(openLogs), keyEquivalent: "")
        logsItem.target = self
        menu.addItem(logsItem)

        let quitItem = NSMenuItem(title: "메뉴바 아이콘 종료", action: #selector(quitBar), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)

        statusItem.menu = menu
        updateIcon()
        refreshStatus()

        timer = Timer.scheduledTimer(withTimeInterval: 4.0, repeats: true) { [weak self] _ in
            self?.refreshStatus()
        }
    }

    func menuWillOpen(_ menu: NSMenu) {
        refreshStatus()
    }

    private func updateIcon() {
        if let button = statusItem.button {
            let symbolName = isRunning ? "captions.bubble.fill" : "captions.bubble"
            if let img = NSImage(systemSymbolName: symbolName, accessibilityDescription: "Scripter Web") {
                img.isTemplate = true
                button.image = img
                button.title = ""
            } else {
                button.title = isRunning ? "SW●" : "SW○"
            }
            button.appearsDisabled = !isRunning && !isBusy
        }

        if isBusy {
            statusMenuItem.title = "Scripter Web — \(busyLabel)"
            toggleMenuItem.title = busyLabel
            toggleMenuItem.isEnabled = false
            openMenuItem.isEnabled = false
        } else if isRunning {
            statusMenuItem.title = "Scripter Web — 켜짐 (:\(port))"
            toggleMenuItem.title = "끄기"
            toggleMenuItem.isEnabled = true
            openMenuItem.isEnabled = true
        } else {
            statusMenuItem.title = "Scripter Web — 꺼짐"
            toggleMenuItem.title = "켜기"
            toggleMenuItem.isEnabled = true
            openMenuItem.isEnabled = false
        }
    }

    private func refreshStatus() {
        guard let url = URL(string: "http://127.0.0.1:\(port)/health") else { return }
        var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 1.5)
        req.httpMethod = "GET"
        URLSession.shared.dataTask(with: req) { [weak self] _, resp, _ in
            let ok = (resp as? HTTPURLResponse)?.statusCode == 200
            DispatchQueue.main.async {
                guard let self else { return }
                self.isRunning = ok
                self.updateIcon()
            }
        }.resume()
    }

    @objc private func togglePower() {
        guard !isBusy else { return }
        let wantOn = !isRunning
        isBusy = true
        busyLabel = wantOn ? "켜는 중…" : "끄는 중…"
        updateIcon()

        let script = scriptPath
        let arg = wantOn ? "on" : "off"
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            let proc = Process()
            proc.executableURL = URL(fileURLWithPath: "/bin/bash")
            proc.arguments = [script, arg]
            let errPipe = Pipe()
            proc.standardError = errPipe
            proc.standardOutput = Pipe()
            var errMsg: String?
            do {
                try proc.run()
                proc.waitUntilExit()
                if proc.terminationStatus != 0 {
                    let data = errPipe.fileHandleForReading.readDataToEndOfFile()
                    errMsg = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines)
                }
            } catch {
                errMsg = error.localizedDescription
            }
            DispatchQueue.main.async {
                guard let self else { return }
                self.isBusy = false
                self.busyLabel = ""
                if let errMsg, !errMsg.isEmpty {
                    let alert = NSAlert()
                    alert.messageText = "Scripter Web"
                    alert.informativeText = errMsg
                    alert.runModal()
                }
                self.refreshStatus()
            }
        }
    }

    @objc private func openPage() {
        if let url = URL(string: "http://127.0.0.1:\(port)") {
            NSWorkspace.shared.open(url)
        }
    }

    @objc private func openLogs() {
        let path = logPath
        if FileManager.default.fileExists(atPath: path) {
            NSWorkspace.shared.open(URL(fileURLWithPath: path))
        } else {
            let dir = (path as NSString).deletingLastPathComponent
            NSWorkspace.shared.open(URL(fileURLWithPath: dir))
        }
    }

    @objc private func quitBar() {
        NSApp.terminate(nil)
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
