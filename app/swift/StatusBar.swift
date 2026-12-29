// The menu-bar item and its menu, drawn with AppKit.
// Tauri's tray only takes a plain title, so it cannot hold a fixed width or align a symbol
// with its number. app/src/bar.rs decides every word and sends it here as JSON.
// This file only draws, and reports each click back by its action id.

import AppKit

/// What to show. Mirrors `View` in app/src/bar.rs.
private struct BarView: Decodable, Equatable {
    enum State: String, Decodable { case full, holding, charging, battery, weak, loading, unknown }
    let preset: String
    let state: State
    let percent: Int?
    /// Short texts for the bar.
    let time, net, input, load: String
    /// Longer texts for the menu.
    let title, subtitle, charge: String
    let columns, details: [[String]]
    /// The whole reading as one sentence, for VoiceOver and the tooltip.
    let spoken: String
    let login: Bool
    /// Why the login check or the last menu action failed, empty when neither did.
    let error: String
    /// Result of the last "Install Command-Line Tool" click, empty before the first one.
    let note: String
}

private typealias Action = @convention(c) (UnsafePointer<CChar>) -> Void

/// Adds the item to the menu bar. `presets` is a JSON list of `[id, label]`.
/// Call once, on the main thread.
@_cdecl("wattop_bar_start")
@MainActor
public func wattopBarStart(
    _ presets: UnsafePointer<CChar>, _ action: @escaping @convention(c) (UnsafePointer<CChar>) -> Void
) {
    // Without the list the item still works. Only the submenu is empty.
    controller = StatusBar(presets: decode([[String]].self, presets, "preset list") ?? [], action: action)
}

/// Shows a new reading, as `View` JSON. Any thread can call it.
@_cdecl("wattop_bar_update")
public func wattopBarUpdate(_ json: UnsafePointer<CChar>) {
    // The sampling thread has no autorelease pool that drains.
    autoreleasepool {
        guard let view = decode(BarView.self, json, "bar view") else { return }
        DispatchQueue.main.async { MainActor.assumeIsolated { controller?.show(view) } }
    }
}

/// Reads JSON from the Rust side. It fails when the types here and in bar.rs drift apart, and
/// then the bar keeps its last reading, so log the reason.
private func decode<T: Decodable>(_ type: T.Type, _ json: UnsafePointer<CChar>, _ what: String) -> T? {
    do {
        return try JSONDecoder().decode(type, from: Data(String(cString: json).utf8))
    } catch {
        NSLog("level=error app=wattop msg=\"bad %@ JSON\" cause=%@", what, String(describing: error).debugDescription)
        return nil
    }
}

@MainActor private var controller: StatusBar?

@MainActor private final class StatusBar: NSObject {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    private let summary = SummaryView(frame: NSRect(x: 0, y: 0, width: 330, height: 207))
    private let action: Action
    private var presets: [NSMenuItem] = []
    private var login = NSMenuItem()
    private var error = NSMenuItem()
    private var note = NSMenuItem()
    private var last: BarView?

    init(presets list: [[String]], action: @escaping Action) {
        self.action = action
        super.init()
        let menu = NSMenu(title: "Wattop")
        menu.autoenablesItems = false
        let top = NSMenuItem()
        summary.autoresizingMask = [.width]
        top.view = summary
        menu.addItem(top)
        menu.addItem(.separator())
        add("Open Terminal Dashboard", "open", to: menu)
        let show = menu.addItem(withTitle: "Show in Menu Bar", action: nil, keyEquivalent: "")
        let choices = NSMenu(title: show.title)
        choices.autoenablesItems = false
        presets = list.filter { $0.count == 2 }.map { add($0[1], "preset:" + $0[0], to: choices) }
        show.submenu = choices
        menu.addItem(.separator())
        login = add("Launch at Login", "login", to: menu)
        error = addLine(to: menu)
        add("Install Command-Line Tool", "install_cli", to: menu)
        note = addLine(to: menu)
        menu.addItem(.separator())
        add("Quit Wattop", "quit", to: menu)
        item.menu = menu
        item.button?.imagePosition = .imageOnly
    }

    @discardableResult
    private func add(_ title: String, _ id: String, to menu: NSMenu) -> NSMenuItem {
        let entry = menu.addItem(withTitle: title, action: #selector(clicked(_:)), keyEquivalent: "")
        entry.target = self
        entry.representedObject = id
        return entry
    }

    /// A line of text that is hidden until it has a message.
    private func addLine(to menu: NSMenu) -> NSMenuItem {
        let line = menu.addItem(withTitle: "", action: nil, keyEquivalent: "")
        line.isEnabled = false
        line.isHidden = true
        return line
    }

    @objc private func clicked(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? String else { return }
        id.withCString { action($0) }
    }

    func show(_ view: BarView) {
        guard view != last else { return }
        last = view
        let image = barImage(view)
        item.length = image.size.width
        item.button?.image = image
        item.button?.toolTip = view.spoken
        item.button?.setAccessibilityLabel(view.spoken)
        summary.reading = view
        for preset in presets {
            preset.state = preset.representedObject as? String == "preset:" + view.preset ? .on : .off
        }
        login.state = view.login ? .on : .off
        // Only an attributed title keeps the line breaks.
        error.attributedTitle = NSAttributedString(
            string: view.error,
            attributes: [.font: NSFont.menuFont(ofSize: 0), .foregroundColor: NSColor.secondaryLabelColor])
        error.isHidden = view.error.isEmpty
        note.title = view.note
        note.isHidden = view.note.isEmpty
    }
}

// MARK: - Drawing

/// Layout in points from the top left. AppKit draws text and symbols unflipped.
private struct Canvas {
    let height: CGFloat

    func rect(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) -> NSRect {
        NSRect(x: x, y: height - y - h, width: w, height: h)
    }

    func box(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ r: CGFloat, _ ink: NSColor) {
        ink.setFill()
        NSBezierPath(roundedRect: rect(x, y, w, h), xRadius: r, yRadius: r).fill()
    }

    /// Draws one line. `align` 0 starts at `x`, 0.5 centres on it and 1 ends at it.
    /// A text wider than `maxWidth` ends in an ellipsis.
    func label(
        _ text: String, _ x: CGFloat, _ centerY: CGFloat, _ font: NSFont, _ ink: NSColor,
        align: CGFloat = 0, maxWidth: CGFloat
    ) {
        let style = NSMutableParagraphStyle()
        style.lineBreakMode = .byTruncatingTail
        let line = NSAttributedString(
            string: text, attributes: [.font: font, .foregroundColor: ink, .paragraphStyle: style])
        let size = line.size()
        let width = min(ceil(size.width), maxWidth)
        let bottom = snap(height - centerY - size.height / 2)
        line.draw(in: NSRect(x: snap(x - align * width), y: bottom, width: width, height: ceil(size.height)))
    }

    /// Draws an SF Symbol in one colour. They need macOS 11; before it the text stands alone.
    func symbol(
        _ name: String, _ centerX: CGFloat, _ centerY: CGFloat, _ size: CGFloat,
        _ weight: NSFont.Weight, _ ink: NSColor
    ) {
        guard #available(macOS 11.0, *) else { return }
        var style = NSImage.SymbolConfiguration(pointSize: size, weight: weight)
        // Some symbols, such as the laptop, shade a part in grey by default.
        if #available(macOS 13.0, *) { style = style.applying(.preferringMonochrome()) }
        guard let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)?
            .withSymbolConfiguration(style)
        else { return }
        let s = image.size
        let frame = rect(snap(centerX - s.width / 2), snap(centerY - s.height / 2), s.width, s.height)
        layer {
            image.draw(in: frame)
            ink.setFill()
            frame.fill(using: .sourceIn)
        }
    }

    /// Runs `draw` on its own layer, so that its blend modes cannot touch what is below.
    func layer(_ draw: () -> Void) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        context.beginTransparencyLayer(auxiliaryInfo: nil)
        draw()
        context.endTransparencyLayer()
    }
}

/// Rounds to half a point, one pixel on a Retina display.
private func snap(_ value: CGFloat) -> CGFloat { (2 * value).rounded() / 2 }

private func digits(_ size: CGFloat, _ weight: NSFont.Weight) -> NSFont {
    .monospacedDigitSystemFont(ofSize: size, weight: weight)
}

/// The battery: a 30 x 14 pt body whose 25 pt track fills with the charge.
/// "!" marks a charger too weak for the load, and "?" a failed reading.
private func gauge(_ c: Canvas, _ x: CGFloat, _ y: CGFloat, _ view: BarView, _ ink: NSColor) {
    c.layer {
        let body = NSBezierPath(roundedRect: c.rect(x, y, 30, 14), xRadius: 3.5, yRadius: 3.5)
        body.append(NSBezierPath(roundedRect: c.rect(x + 1.5, y + 1.5, 27, 11), xRadius: 2, yRadius: 2))
        body.windingRule = .evenOdd
        ink.setFill()
        body.fill()
        c.box(x + 31, y + 4.5, 1.5, 5, 0.75, ink)
        guard let percent = view.percent else {
            if view.state == .unknown { c.symbol("questionmark", x + 15, y + 7, 9, .bold, ink) }
            return
        }
        let charge = CGFloat(min(max(percent, 0), 100))
        if charge > 0 { c.box(x + 2.5, y + 2.5, max(snap(charge * 0.25), 1), 9, 1.5, ink) }
        guard view.state == .weak else { return }
        // Keep the mark on the wider side of the fill's edge. On the fill, cut it out.
        let cut = charge >= 50
        let context = NSGraphicsContext.current?.cgContext
        context?.saveGState()
        if cut { context?.setBlendMode(.destinationOut) }
        c.symbol("exclamationmark", x + (cut ? 9 : 21), y + 7, 9, .heavy, ink)
        context?.restoreGState()
    }
}

/// The item's picture, a template that macOS tints for light, dark and selected bars.
/// Each preset keeps one width, so a new digit never moves the neighbours.
/// macOS pads the item on both sides, so the picture has no margin of its own.
private func barImage(_ view: BarView) -> NSImage {
    let width: CGFloat
    let draw: (Canvas) -> Void
    switch view.preset {
    case "battery_flow":
        width = 88
        draw = { c in
            gauge(c, 1, 4, view, .black)
            c.label(view.net, 38, 11, digits(13, .medium), .black, maxWidth: 50)
        }
    case "input_load":
        width = 134
        draw = { c in
            c.symbol("powerplug.fill", 10, 11, 13, .regular, .black)
            c.label(view.input, 22, 11, digits(13, .regular), .black, maxWidth: 42)
            c.symbol("laptopcomputer", 80, 11, 13, .medium, .black)
            c.label(view.load, 92, 11, digits(13, .medium), .black, maxWidth: 42)
        }
    default:
        width = 60
        draw = { c in
            c.symbol(symbolName(view.state), 10, 11, 13, .medium, .black)
            c.label(view.time, 21, 11, digits(13, .medium), .black, maxWidth: 39)
        }
    }
    let image = NSImage(size: NSSize(width: width, height: 22), flipped: false) { bounds in
        draw(Canvas(height: bounds.height))
        return true
    }
    image.isTemplate = true
    return image
}

private func symbolName(_ state: BarView.State) -> String {
    switch state {
    case .full, .holding: return "powerplug.fill"
    case .charging: return "bolt.fill"
    case .battery: return "hourglass"
    case .weak: return "bolt.trianglebadge.exclamationmark.fill"
    case .loading: return "ellipsis"
    case .unknown: return "questionmark.circle"
    }
}

/// The read-only summary at the top of the menu.
private final class SummaryView: NSView {
    var reading: BarView? {
        didSet {
            needsDisplay = true
            setAccessibilityLabel(reading?.spoken)
        }
    }

    override func isAccessibilityElement() -> Bool { true }
    override func accessibilityRole() -> NSAccessibility.Role? { .staticText }

    override func draw(_ dirtyRect: NSRect) {
        guard let view = reading else { return }
        let c = Canvas(height: bounds.height)
        let left: CGFloat = 17
        let right = bounds.width - 17
        let primary = NSColor.labelColor
        let secondary = NSColor.secondaryLabelColor

        gauge(c, left, 15, view, primary)
        c.label(view.title, 59, 21, .systemFont(ofSize: 16, weight: .semibold), primary, maxWidth: right - 115)
        c.label(view.charge, right, 21, digits(16, .semibold), primary, align: 1, maxWidth: 50)
        c.label(view.subtitle, 59, 40, .systemFont(ofSize: 12), secondary, maxWidth: right - 59)

        let step = (right - left) / CGFloat(max(view.columns.count, 1))
        for (index, column) in view.columns.enumerated() where column.count == 2 {
            let center = left + step * (CGFloat(index) + 0.5)
            if index > 0 { c.box(center - step / 2, 64, 0.5, 34, 0, .separatorColor) }
            c.label(column[0], center, 69, .systemFont(ofSize: 12, weight: .medium), secondary, align: 0.5, maxWidth: step - 8)
            c.label(column[1], center, 89, digits(16, .semibold), primary, align: 0.5, maxWidth: step - 8)
        }
        c.box(left, 111, right - left, 0.5, 0, .separatorColor)
        for (index, row) in view.details.enumerated() where row.count == 2 {
            let y = CGFloat(index) * 21 + 129
            c.label(row[0], left, y, .systemFont(ofSize: 13), secondary, maxWidth: 110)
            c.label(row[1], right, y, digits(13, .regular), primary, align: 1, maxWidth: right - left - 120)
        }
    }
}
