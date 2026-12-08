import SwiftUI
import AppKit

/// Development aid: with APP_SNAPSHOT_DIR set, walk the UI state and write a PNG of every visible
/// window per step, then quit. Draws the window's own view hierarchy, so no screen-recording
/// permission is needed. Call `SnapshotDriver.start(store:)` from applicationDidFinishLaunching.
@MainActor
enum SnapshotDriver {
    static var directory: URL? { ProcessInfo.processInfo.environment["APP_SNAPSHOT_DIR"].map { URL(fileURLWithPath: $0) } }

    static func start(store: AppStore) {
        guard let dir = directory else { return }
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        Task { @MainActor in
            try? await Task.sleep(nanoseconds: 2_500_000_000)
            if let ws = ProcessInfo.processInfo.environment["APP_SNAPSHOT_WS"] { store.openWorkspace(URL(fileURLWithPath: ws)) }
            try? await Task.sleep(nanoseconds: 5_000_000_000)          // discovery, git status, network
            for (i, s) in AppSection.allCases.enumerated() {
                store.section = s
                try? await Task.sleep(nanoseconds: 2_000_000_000)
                shoot(dir, String(format: "%02d-%@", i, s.rawValue))
            }
            // Sheets are separate windows: they are written with a -w<n> suffix.
            store.showNewProject = true
            try? await Task.sleep(nanoseconds: 1_500_000_000)
            shoot(dir, "40-new-project")
            store.showNewProject = false
            NSApp.terminate(nil)
        }
    }

    static func shoot(_ dir: URL, _ name: String) {
        for (n, window) in NSApp.windows.enumerated() where window.isVisible {
            guard let view = window.contentView?.superview ?? window.contentView,
                  let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { continue }
            view.cacheDisplay(in: view.bounds, to: rep)
            guard let png = rep.representation(using: .png, properties: [:]) else { continue }
            try? png.write(to: dir.appendingPathComponent("\(name)\(n == 0 ? "" : "-w\(n)").png"))
        }
    }
}
