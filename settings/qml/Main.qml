import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

ApplicationWindow {
    id: root
    /// Lista izbora + trenutna vrijednost ako je nema u listi (npr. font koji više nije instaliran)
    function withCurrent(list, cur) { return cur !== "" && list.indexOf(cur) < 0 ? [cur].concat(list) : list }
    // zatvaranje sa neprimijenjenim izmjenama: pitaj (inače se izgube bez traga)
    property bool forceClose: false
    onClosing: (close) => {
        if (backend.dirty && !forceClose) {
            close.accepted = false
            unsavedDialog.open()
        }
    }
    visible: true
    width: 1040
    height: 700
    minimumWidth: 760
    minimumHeight: 520
    title: qsTr("WaveWM Settings") + (backend.dirty ? " •" : "")

    // Prozor se boji bojama trenutno odabrane teme
    readonly property var t: backend.theme
    readonly property color cBg: t.bg !== undefined ? t.bg : "#1a1b26"
    readonly property color cAlt: t.bgAlt !== undefined ? t.bgAlt : "#24253a"
    readonly property color cFg: t.fg !== undefined ? t.fg : "#c0caf5"
    readonly property color cDim: t.fgDim !== undefined ? t.fgDim : "#6272a4"
    readonly property color cAccent: t.accent !== undefined ? t.accent : "#7aa2f7"
    readonly property color cBorder: t.border !== undefined ? t.border : "#2e3052"
    readonly property color cOnAccent: luminance(cAccent) > 0.55 ? "#101010" : "#ffffff"
    readonly property color cDanger: t.closeColor !== undefined ? t.closeColor : "#f7768e"

    function luminance(c) { return 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b }

    color: cBg
    palette.window: cBg
    palette.windowText: cFg
    palette.base: cAlt
    palette.text: cFg
    palette.button: cAlt
    palette.buttonText: cFg
    palette.highlight: cAccent
    palette.highlightedText: cOnAccent
    // Basic stil: istaknut red u padajućoj listi ima pozadinu `light` i tekst `highlightedText`
    palette.light: cAccent
    palette.midlight: Qt.darker(cAccent, 1.1)
    palette.mid: cBorder
    palette.dark: cBorder

    property int page: 0
    // minuti za stranicu „Ekran“; vrednost upisana ručno se dodaje da bi se videla
    function minuteOpts(current) {
        const base = [0, 1, 2, 3, 5, 10, 15, 20, 30, 45, 60, 120, 180]
        const list = base.indexOf(current) >= 0 ? base : base.concat([current]).sort((a, b) => a - b)
        return list.map(m => ({ value: m, label: m === 0 ? qsTr("never") : m < 60 ? qsTr("%1 min").arg(m)
                                                 : (m % 60 === 0 ? qsTr("%1 h").arg(m / 60) : qsTr("%1 min").arg(m)) }))
    }
    readonly property var hintOpts: [{ v: "none", t: qsTr("Off") }, { v: "slight", t: qsTr("Slight (recommended)") },
                                     { v: "medium", t: qsTr("Medium") }, { v: "full", t: qsTr("Full (sharp, coarse)") }]
    readonly property var subpixelOpts: [{ v: "none", t: qsTr("Grayscale (OLED, unusual panels)") }, { v: "rgb", t: qsTr("RGB (most LCD screens)") },
                                         { v: "bgr", t: qsTr("BGR") }, { v: "vrgb", t: qsTr("Vertical RGB") }, { v: "vbgr", t: qsTr("Vertical BGR") }]
    readonly property var lcdOpts: [{ v: "none", t: qsTr("No filter") }, { v: "default", t: qsTr("Default") }, { v: "light", t: qsTr("Light") }]
    readonly property var qtThemeOpts: [{ v: "", t: qsTr("Leave as is") }, { v: "qt6ct", t: qsTr("qt6ct") },
                                        { v: "kvantum", t: qsTr("Kvantum (via qt6ct)") }, { v: "gtk3", t: qsTr("Follow GTK theme") }]
    function optIndex(list, v) {
        for (var i = 0; i < list.length; ++i) if (list[i].v === v) return i
        return 0
    }
    // ---- widgeti (stranica „Widgeti“) ----
    readonly property var widgetInfo: ({
        clock: { title: qsTr("Clock and date"), desc: qsTr("A large clock and today's date.") },
        weather: { title: qsTr("Weather"), desc: qsTr("Current weather and a 3-day forecast; click the widget to refresh.") },
        system: { title: qsTr("System"), desc: qsTr("Rings for CPU, memory and temperature; updated every 2 s.") },
        pomodoro: { title: qsTr("Pomodoro"), desc: qsTr("A timer for focused work blocks, with breaks, a notification and a sound.") },
        countdown: { title: qsTr("Countdown"), desc: qsTr("Time left until a deadline, a trip or a holiday.") },
        note: { title: qsTr("Note"), desc: qsTr("A sticky note: click and type, it saves itself.") },
        todo: { title: qsTr("To-do list"), desc: qsTr("A short task list: Enter adds, the circle completes, double-click edits.") },
        world: { title: qsTr("World clock"), desc: qsTr("The time in other cities, the hour difference and day/night.") },
        shifts: { title: qsTr("Shifts"), desc: qsTr("A repeating shift rotation: today, tomorrow and the next 7 days.") },
        tea: { title: qsTr("Tea timer"), desc: qsTr("Click a kind of tea; when it's done you get a notification and a sound.") },
        quote: { title: qsTr("Quote of the day"), desc: qsTr("A new quote or proverb every day (or your own word of the day); click for the next one.") }
    })
    function wgOn(n) {
        return n === "clock" ? backend.widgetClock : n === "weather" ? backend.widgetWeather
             : n === "system" ? backend.widgetSystem : n === "pomodoro" ? backend.widgetPomodoro
             : n === "countdown" ? backend.widgetCountdown : n === "note" ? backend.widgetNote
             : n === "todo" ? backend.widgetTodo : n === "world" ? backend.widgetWorld
             : n === "shifts" ? backend.widgetShifts : n === "tea" ? backend.widgetTea
             : n === "quote" ? backend.widgetQuote : false
    }
    function setWgOn(n, v) {
        if (n === "clock") backend.widgetClock = v
        else if (n === "weather") backend.widgetWeather = v
        else if (n === "system") backend.widgetSystem = v
        else if (n === "pomodoro") backend.widgetPomodoro = v
        else if (n === "countdown") backend.widgetCountdown = v
        else if (n === "note") backend.widgetNote = v
        else if (n === "todo") backend.widgetTodo = v
        else if (n === "world") backend.widgetWorld = v
        else if (n === "shifts") backend.widgetShifts = v
        else if (n === "tea") backend.widgetTea = v
        else if (n === "quote") backend.widgetQuote = v
    }
    // visine pravougaonika u umanjenom ekranu (srazmerno pravim karticama)
    readonly property var miniH: ({ clock: 12, weather: 17, system: 13, pomodoro: 14, countdown: 9, note: 18, todo: 10,
                                    world: 10, shifts: 14, tea: 11, quote: 10 })
    function widgetsOnCount() {
        var n = 0
        for (var i = 0; i < backend.widgetOrder.length; ++i) if (wgOn(backend.widgetOrder[i])) ++n
        return n
    }
    // Navigacija u dva nivoa, kao u velikim okruženjima: bočna traka = grupe, gore = tabovi grupe.
    // `page` je indeks stranice u StackLayout-u (redosled stranica ispod se ne menja).
    readonly property var groups: [
        { name: qsTr("Appearance"), icon: "◐", tabs: [
            { label: qsTr("Theme"), page: 0, kw: qsTr("colors titlebar title bar buttons theme") },
            { label: qsTr("Wallpaper"), page: 1, kw: qsTr("image picture slideshow wallpaper background folder monitor") },
            { label: qsTr("Fonts"), page: 2, kw: qsTr("text font hinting antialiasing dpi") },
            { label: qsTr("Cursor"), page: 4, kw: qsTr("pointer mouse size cursor theme") },
            { label: qsTr("Application style"), page: 19, kw: qsTr("qt gtk qt6ct kvantum icons application style") } ] },
        { name: qsTr("Windows"), icon: "❏", tabs: [
            { label: qsTr("Behavior"), page: 7, kw: qsTr("focus snap tiling title bar border alt tab animations osd") },
            { label: qsTr("Workspaces"), page: 18, kw: qsTr("desktops count names workspaces") },
            { label: qsTr("Rules"), page: 8, kw: qsTr("rules application class title always on top") } ] },
        { name: qsTr("Keyboard & Mouse"), icon: "⌨", tabs: [
            { label: qsTr("Keyboard"), page: 5, kw: qsTr("layout language cyrillic latin caps lock") },
            { label: qsTr("Mouse & Touchpad"), page: 3, kw: qsTr("speed scroll left-handed tap touchpad") },
            { label: qsTr("Shortcuts"), page: 6, kw: qsTr("shortcuts keys combinations win super hotkeys") } ] },
        { name: qsTr("Desktop"), icon: "▦", tabs: [
            { label: qsTr("Widgets"), page: 16, kw: qsTr("widget clock system pomodoro note todo shifts tea quote world clock") },
            { label: qsTr("Icons"), page: 17, kw: qsTr("icons desktop files grid") },
            { label: qsTr("Menu"), page: 11, kw: qsTr("menu right click openbox categories") },
            { label: qsTr("Weather"), page: 15, kw: qsTr("weather forecast city temperature runner") } ] },
        { name: qsTr("System"), icon: "◉", tabs: [
            { label: qsTr("Screen"), page: 14, kw: qsTr("blank lock screensaver screen saver dpms idle") },
            { label: qsTr("Notifications"), page: 13, kw: qsTr("notifications do not disturb") },
            { label: qsTr("Applications"), page: 10, kw: qsTr("default terminal browser files polkit password") },
            { label: qsTr("Startup"), page: 9, kw: qsTr("autostart login startup programs") },
            { label: qsTr("Screenshots"), page: 12, kw: qsTr("screenshot capture video recording print") },
            { label: qsTr("Language"), page: 20, kw: qsTr("language translation english serbian locale") + " language jezik језик english srpski" } ] }
    ]
    property var lastTab: ({})                 // grupa → poslednja otvorena stranica
    readonly property int group: {
        for (var g = 0; g < groups.length; ++g)
            for (var t = 0; t < groups[g].tabs.length; ++t) if (groups[g].tabs[t].page === page) return g
        return 0
    }
    function openGroup(g) {
        var p = lastTab[g]
        page = p !== undefined ? p : groups[g].tabs[0].page
    }
    function addWallpaperFolder() {
        picker.pick("folder", qsTr("Choose a wallpapers folder"), "", p => backend.addWallpaperFolder(p))
    }
    function pickWallpaperImage() {
        // kreće od trenutne slike, pa od prvog foldera sa pozadinama, pa od ličnog foldera
        const start = backend.wallpaperPath !== "" ? backend.wallpaperPath : (backend.wallpaperFolders.length > 0 ? backend.wallpaperFolders[0] : "")
        picker.pick("image", qsTr("Choose a wallpaper image"), start, p => backend.wallpaperPath = p)
    }
    function openPage(p) {
        page = p
        var m = lastTab; m[group] = p; lastTab = m
    }
    function nextTab(step) {
        var tabs = groups[group].tabs
        for (var i = 0; i < tabs.length; ++i)
            if (tabs[i].page === page) { openPage(tabs[(i + step + tabs.length) % tabs.length].page); return }
    }
    // pretraga bez obzira na kvačice i velika slova
    function fold(t) {
        return t.toLowerCase().replace(/[čć]/g, "c").replace(/š/g, "s").replace(/ž/g, "z").replace(/đ/g, "dj")
    }
    function searchResults(q) {
        var out = [], f = fold(q.trim())
        if (f === "") return out
        for (var g = 0; g < groups.length; ++g)
            for (var t = 0; t < groups[g].tabs.length; ++t) {
                var tab = groups[g].tabs[t]
                if (fold(tab.label + " " + groups[g].name + " " + tab.kw).indexOf(f) >= 0)
                    out.push({ group: g, page: tab.page, label: tab.label, path: groups[g].name })
            }
        return out
    }
    Shortcut { sequence: "Ctrl+F"; onActivated: navSearch.forceActiveFocus() }
    Shortcut { sequence: "Ctrl+Tab"; onActivated: root.nextTab(1) }
    Shortcut { sequence: "Ctrl+Shift+Tab"; onActivated: root.nextTab(-1) }
    Shortcut { sequence: "Ctrl+PgDown"; onActivated: root.nextTab(1) }
    Shortcut { sequence: "Ctrl+PgUp"; onActivated: root.nextTab(-1) }


    // ---- pravila po aplikaciji ----
    readonly property var triOpts: [qsTr("leave"), qsTr("yes"), qsTr("no")]
    function ruleSummary(r) {
        var cond = []
        if (r.cls) cond.push(qsTr("class: %1").arg(r.cls))
        if (r.title) cond.push(qsTr("title contains: %1").arg(r.title))
        var act = []
        if (r.workspace > 0) act.push(qsTr("workspace %1").arg(r.workspace))
        if (r.width > 0 && r.height > 0) act.push(r.width + "×" + r.height)
        if (r.above === 1) act.push(qsTr("always on top")); else if (r.above === 2) act.push(qsTr("never on top"))
        if (r.sticky === 1) act.push(qsTr("on all workspaces")); else if (r.sticky === 2) act.push(qsTr("on one workspace only"))
        if (r.titlebar === 1) act.push(qsTr("with title bar")); else if (r.titlebar === 2) act.push(qsTr("without title bar"))
        if (r.maximized === 1) act.push(qsTr("maximized")); else if (r.maximized === 2) act.push(qsTr("not maximized"))
        if (r.skipTaskbar === 1) act.push(qsTr("hidden from the panel")); else if (r.skipTaskbar === 2) act.push(qsTr("shown in the panel"))
        return { cond: cond.join("  +  "), act: act.length ? act.join(", ") : qsTr("nothing changes") }
    }

    function layoutName(code) {
        for (var i = 0; i < backend.layoutChoices.length; ++i)
            if (backend.layoutChoices[i].code === code) return backend.layoutChoices[i].name
        return code
    }
    function indexOfCode(list, code) {
        for (var i = 0; i < list.length; ++i) if (list[i].code === code) return i
        return 0
    }

    // Stranica sadržaja: razmaci od ruba i okomiti raspored djece
    component Page: Item {
        default property alias content: col.data
        property alias spacing: col.spacing
        ColumnLayout {
            id: col
            anchors.fill: parent
            anchors.margins: 24
            spacing: 14
        }
    }
    // naslov stranice: grupa i tab su već gore, pa se ne ponavlja (ostaje u kodu kao opis odeljka)
    component Heading: Label {
        visible: false
        font.pixelSize: 22
        font.bold: true
        color: root.cFg
    }
    // podnaslov odeljka unutar stranice
    component Section: Label {
        font.pixelSize: 16
        font.bold: true
        color: root.cFg
        Layout.topMargin: 6
    }
    component Hint: Label {
        color: root.cDim
        wrapMode: Text.WordWrap
        font.pixelSize: 13
        Layout.fillWidth: true
    }
    component Card: Rectangle {
        color: root.cAlt
        radius: 10
        border.color: root.cBorder
        border.width: 1
    }
    component Check: Switch {
        id: ck
        indicator: Rectangle {
            implicitWidth: 44
            implicitHeight: 24
            x: ck.leftPadding
            y: ck.height / 2 - height / 2
            radius: 12
            color: ck.checked ? root.cAccent : root.cBorder
            Rectangle {
                x: ck.checked ? parent.width - width - 3 : 3
                y: 3
                width: 18; height: 18; radius: 9
                color: ck.checked ? root.cOnAccent : root.cFg
                Behavior on x { NumberAnimation { duration: 100 } }
            }
        }
        contentItem: Label { text: ck.text; color: root.cFg; leftPadding: ck.indicator.width + 10; verticalAlignment: Text.AlignVCenter }
    }
    // izbor minuta (stranica „Ekran“): 0 = nikad
    component MinutesBox: ComboBox {
        property int minutes: 0
        signal picked(int m)
        Layout.preferredWidth: 140
        textRole: "label"; valueRole: "value"
        model: root.minuteOpts(minutes)
        currentIndex: { count; return Math.max(0, indexOfValue(minutes)) }
        onActivated: picked(currentValue)
    }

    // mala slika widgeta za stranicu „Widgeti“
    component WidgetIcon: Rectangle {
        id: wi
        property string kind
        property bool active
        implicitWidth: 44; implicitHeight: 44
        radius: 10
        color: active ? Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.16) : root.cBg
        border.color: active ? root.cAccent : root.cBorder
        Canvas {
            anchors.fill: parent
            readonly property color fg: wi.active ? root.cAccent : root.cDim
            readonly property color track: root.cBorder
            onFgChanged: requestPaint()
            onTrackChanged: requestPaint()
            Component.onCompleted: requestPaint()
            onPaint: {
                var c = getContext("2d"); c.reset()
                c.lineWidth = 2.5; c.lineCap = "round"; c.strokeStyle = fg; c.fillStyle = fg
                var k = wi.kind
                if (k === "clock") {
                    c.beginPath(); c.arc(22, 22, 13, 0, 2 * Math.PI); c.stroke()
                    c.beginPath(); c.moveTo(22, 22); c.lineTo(22, 14); c.moveTo(22, 22); c.lineTo(28, 25); c.stroke()
                } else if (k === "weather") {
                    c.beginPath(); c.arc(18, 18, 6, 0, 2 * Math.PI); c.fill()
                    for (var i = 0; i < 8; ++i) {
                        var a = i * Math.PI / 4
                        c.beginPath(); c.moveTo(18 + Math.cos(a) * 9, 18 + Math.sin(a) * 9)
                        c.lineTo(18 + Math.cos(a) * 11.5, 18 + Math.sin(a) * 11.5); c.stroke()
                    }
                    c.fillStyle = wi.color.a > 0.5 ? wi.color : root.cAlt
                    c.beginPath(); c.arc(24, 29, 6, 0, 2 * Math.PI); c.arc(30, 26, 6.5, 0, 2 * Math.PI)
                    c.arc(34, 30, 5, 0, 2 * Math.PI); c.fill()
                    c.beginPath(); c.moveTo(19, 34); c.lineTo(38, 34); c.stroke()
                    c.beginPath(); c.arc(24, 29, 6, Math.PI * 0.5, Math.PI * 1.5); c.stroke()
                    c.beginPath(); c.arc(30, 26, 6.5, Math.PI * 1.1, Math.PI * 1.9); c.stroke()
                    c.beginPath(); c.arc(34, 30, 5, Math.PI * 1.6, Math.PI * 0.5); c.stroke()
                } else if (k === "system") {
                    var vals = [0.7, 0.45, 0.85]
                    for (var j = 0; j < 3; ++j) {
                        var x = 10 + j * 12
                        c.lineWidth = 2.5
                        c.strokeStyle = track; c.beginPath(); c.arc(x, 22, 4.5, 0, 2 * Math.PI); c.stroke()
                        c.strokeStyle = fg; c.beginPath(); c.arc(x, 22, 4.5, -Math.PI / 2, -Math.PI / 2 + vals[j] * 2 * Math.PI); c.stroke()
                    }
                } else if (k === "pomodoro") {
                    c.strokeStyle = track; c.beginPath(); c.arc(22, 24, 12, 0, 2 * Math.PI); c.stroke()
                    c.strokeStyle = fg; c.beginPath(); c.arc(22, 24, 12, -Math.PI / 2, Math.PI * 0.9); c.stroke()
                    c.beginPath(); c.moveTo(22, 12); c.lineTo(22, 8); c.moveTo(22, 10); c.lineTo(26, 7); c.stroke()
                    c.beginPath(); c.arc(22, 24, 2, 0, 2 * Math.PI); c.fill()
                } else if (k === "note") {
                    c.lineWidth = 2.2
                    c.beginPath(); c.moveTo(11, 11); c.lineTo(33, 11); c.lineTo(33, 26); c.lineTo(26, 33); c.lineTo(11, 33); c.closePath(); c.stroke()
                    c.beginPath(); c.moveTo(33, 26); c.lineTo(26, 26); c.lineTo(26, 33); c.stroke()
                    c.lineWidth = 2
                    c.beginPath(); c.moveTo(15, 17); c.lineTo(29, 17); c.moveTo(15, 22); c.lineTo(27, 22); c.moveTo(15, 27); c.lineTo(22, 27); c.stroke()
                } else if (k === "todo") {
                    c.lineWidth = 2
                    for (var t = 0; t < 3; ++t) {
                        var yy = 14 + t * 8
                        c.beginPath(); c.arc(14, yy, 3, 0, 2 * Math.PI); t === 0 ? c.fill() : c.stroke()
                        c.beginPath(); c.moveTo(21, yy); c.lineTo(t === 2 ? 28 : 33, yy); c.stroke()
                    }
                } else if (k === "world") {
                    c.beginPath(); c.arc(22, 22, 13, 0, 2 * Math.PI); c.stroke()
                    c.lineWidth = 1.8
                    c.beginPath(); c.ellipse(16, 9, 12, 26); c.stroke()
                    c.beginPath(); c.moveTo(9, 22); c.lineTo(35, 22); c.moveTo(11, 15); c.lineTo(33, 15); c.moveTo(11, 29); c.lineTo(33, 29); c.stroke()
                } else if (k === "shifts") {
                    var cols = ["#3f8fd8", "#3f8fd8", "#6c5ccf", "#4fa36a"]
                    for (var s2 = 0; s2 < 4; ++s2) {
                        c.fillStyle = wi.active ? cols[s2] : track
                        c.beginPath(); c.arc(10 + s2 * 8, 22, 3.6, 0, 2 * Math.PI); c.fill()
                    }
                    c.beginPath(); c.moveTo(8, 31); c.lineTo(36, 31); c.stroke()
                } else if (k === "tea") {
                    c.beginPath(); c.moveTo(11, 18); c.lineTo(30, 18); c.lineTo(28, 31); c.quadraticCurveTo(27, 34, 24, 34)
                    c.lineTo(17, 34); c.quadraticCurveTo(14, 34, 13, 31); c.closePath(); c.stroke()
                    c.beginPath(); c.arc(32, 23, 4, -Math.PI / 2, Math.PI / 2); c.stroke()
                    c.lineWidth = 1.8
                    c.beginPath(); c.moveTo(17, 14); c.quadraticCurveTo(15, 11, 17, 8); c.moveTo(23, 14); c.quadraticCurveTo(21, 11, 23, 8); c.stroke()
                } else if (k === "quote") {
                    c.font = "bold 30px serif"
                    c.fillText("\u201E", 9, 25)
                    c.lineWidth = 2
                    c.beginPath(); c.moveTo(21, 15); c.lineTo(35, 15); c.moveTo(21, 22); c.lineTo(35, 22); c.moveTo(11, 30); c.lineTo(30, 30); c.stroke()
                } else if (k === "countdown") {
                    c.lineWidth = 2.2
                    c.beginPath(); c.rect(11, 13, 22, 20); c.stroke()
                    c.fillRect(11, 13, 22, 6)
                    c.beginPath(); c.moveTo(16, 10); c.lineTo(16, 15); c.moveTo(28, 10); c.lineTo(28, 15); c.stroke()
                    for (var r = 0; r < 2; ++r) for (var q = 0; q < 3; ++q) c.fillRect(15 + q * 6, 22 + r * 5, 3, 3)
                }
            }
        }
    }

    // padajuća lista unutar kartice (Basic stil inače ima istu boju kao kartica)
    component CardCombo: ComboBox {
        id: cc
        background: Rectangle {
            implicitWidth: 140; implicitHeight: 36
            radius: 7
            color: root.cBg
            border.color: cc.activeFocus || cc.down ? root.cAccent : root.cBorder
        }
    }

    component Field: TextField {
        color: root.cFg
        placeholderTextColor: root.cDim
        selectByMouse: true
        background: Rectangle { radius: 7; color: root.cAlt; border.color: root.cBorder }
    }
    component PrimaryButton: Button {
        id: pb
        contentItem: Label {
            text: pb.text
            color: root.cOnAccent
            font.bold: true
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            radius: 7
            color: !pb.enabled ? root.cBorder : (pb.down ? Qt.darker(root.cAccent, 1.2) : (pb.hovered ? Qt.lighter(root.cAccent, 1.1) : root.cAccent))
        }
        implicitHeight: 36
        implicitWidth: 120
    }
    component FlatButton: Button {
        id: fb
        contentItem: Label {
            text: fb.text
            color: fb.highlighted ? root.cAccent : root.cFg
            font.bold: fb.highlighted
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
        }
        background: Rectangle {
            radius: 7
            color: fb.down ? root.cBorder : (fb.hovered ? Qt.lighter(root.cAlt, 1.25) : root.cAlt)
            border.color: fb.highlighted ? root.cAccent : root.cBorder
            border.width: fb.highlighted ? 2 : 1
        }
        implicitHeight: 36
        implicitWidth: 100
        opacity: enabled ? 1 : 0.45
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        // ── bočna traka ──────────────────────────────────────────────
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 220
            color: root.cAlt

            // stranica ima mnogo: lista se pomjera točkićem kad prozor nije dovoljno visok
            Flickable {
                id: navFlick
                anchors.fill: parent
                anchors.margins: 12
                contentHeight: navCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: navFlick.contentHeight > navFlick.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
            Column {
                id: navCol
                width: navFlick.width
                spacing: 2
                Label {
                    text: "WaveWM"
                    font.pixelSize: 20
                    font.bold: true
                    color: root.cAccent
                    padding: 6
                }
                Item { width: 1; height: 10 }
                // pretraga podešavanja (Ctrl+F)
                TextField {
                    id: navSearch
                    width: parent.width
                    placeholderText: qsTr("Search…  (Ctrl+F)")
                    color: root.cFg
                    placeholderTextColor: root.cDim
                    selectByMouse: true
                    leftPadding: 10
                    background: Rectangle {
                        radius: 8
                        color: root.cBg
                        border.color: navSearch.activeFocus ? root.cAccent : root.cBorder
                    }
                    Keys.onEscapePressed: text = ""
                    Keys.onReturnPressed: {
                        var r = root.searchResults(text)
                        if (r.length) { root.openPage(r[0].page); text = "" }
                    }
                }
                Item { width: 1; height: 8 }
                // rezultati pretrage
                Repeater {
                    model: root.searchResults(navSearch.text)
                    delegate: Rectangle {
                        required property var modelData
                        width: navCol.width
                        height: 44
                        radius: 8
                        color: sma.containsMouse ? root.cBorder : "transparent"
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 12
                            Label { text: modelData.label; color: root.cFg; font.pixelSize: 14 }
                            Label { text: modelData.path; color: root.cDim; font.pixelSize: 11 }
                        }
                        MouseArea {
                            id: sma
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: { root.openPage(modelData.page); navSearch.text = "" }
                        }
                    }
                }
                Label {
                    visible: navSearch.text.trim() !== "" && root.searchResults(navSearch.text).length === 0
                    text: qsTr("Nothing found.")
                    color: root.cDim
                    padding: 8
                }
                // grupe
                Repeater {
                    model: navSearch.text.trim() === "" ? root.groups : []
                    delegate: Rectangle {
                        required property var modelData
                        required property int index
                        objectName: "navGroup"
                        width: navCol.width
                        height: 42
                        radius: 8
                        color: root.group === index ? root.cAccent : (ma.containsMouse ? root.cBorder : "transparent")
                        Row {
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.leftMargin: 12
                            spacing: 12
                            Label {
                                text: modelData.icon
                                width: 22
                                horizontalAlignment: Text.AlignHCenter
                                color: root.group === index ? root.cOnAccent : root.cDim
                                font.pixelSize: 16
                            }
                            Label {
                                text: modelData.name
                                color: root.group === index ? root.cOnAccent : root.cFg
                                font.pixelSize: 15
                                font.bold: root.group === index
                            }
                        }
                        MouseArea {
                            id: ma
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.openGroup(index)
                        }
                    }
                }
            }
            }
            // verzija dole u bočnoj traci
            Label {
                anchors { left: parent.left; bottom: parent.bottom; margins: 18 }
                text: "WaveWM " + backend.version
                color: root.cDim
                font.pixelSize: 11
            }
        }

        // ── sadržaj + donja traka ────────────────────────────────────
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // ime grupe i tabovi
            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 24
                Layout.rightMargin: 24
                Layout.topMargin: 18
                spacing: 10
                Label {
                    text: root.groups[root.group].name
                    font.pixelSize: 22
                    font.bold: true
                    color: root.cFg
                }
                Row {
                    spacing: 4
                    Repeater {
                        model: root.groups[root.group].tabs
                        delegate: Item {
                            required property var modelData
                            readonly property bool current: root.page === modelData.page
                            objectName: "navTab"
                            width: tabLabel.implicitWidth + 28
                            height: 36
                            Rectangle {
                                anchors.fill: parent
                                anchors.bottomMargin: 3
                                radius: 7
                                color: tma.containsMouse && !parent.current ? root.cAlt : "transparent"
                            }
                            Label {
                                id: tabLabel
                                anchors.centerIn: parent
                                anchors.verticalCenterOffset: -2
                                text: modelData.label
                                color: parent.current ? root.cAccent : root.cDim
                                font.pixelSize: 14
                                font.bold: parent.current
                            }
                            Rectangle {
                                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 8; rightMargin: 8 }
                                height: 3
                                radius: 2
                                color: root.cAccent
                                visible: parent.current
                            }
                            MouseArea {
                                id: tma
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.openPage(modelData.page)
                            }
                        }
                    }
                }
                Rectangle { Layout.fillWidth: true; height: 1; color: root.cBorder; Layout.topMargin: -11 }
            }

            StackLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                currentIndex: root.page

                // ===== Teme =====
                Page {
                    Heading { text: qsTr("Window themes") }
                    Hint { text: qsTr("The theme sets the title bar (gradient, title, buttons), window borders and panel colors. Click a theme to select it; \"Apply\" puts it on screen.") }
                    TextField {
                        id: search
                        Layout.fillWidth: true
                        placeholderText: qsTr("Search themes…")
                        color: root.cFg
                        placeholderTextColor: root.cDim
                        background: Rectangle { radius: 7; color: root.cAlt; border.color: root.cBorder }
                    }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        Flow {
                            width: parent.width
                            spacing: 6
                            Repeater {
                                model: backend.themes
                                delegate: ThemeCard {
                                    required property var modelData
                                    visible: search.text === "" || modelData.name.toLowerCase().indexOf(search.text.toLowerCase()) >= 0
                                    width: visible ? 232 : 0
                                    height: visible ? 150 : 0
                                    theme: modelData
                                    selected: backend.currentTheme === modelData.id
                                    onClicked: backend.currentTheme = modelData.id
                                }
                            }
                        }
                    }
                }

                // ===== Pozadina =====
                // Raspored (BUG-015): gore pregled na umanjenom monitoru i podešavanja, ispod folderi, pa galerija.
                // Cela stranica se pomera (i u malom prozoru), galerija nema svoj skrol.
                // Klik na sličicu: „Jedna slika“ → ta slika; „Iz foldera“ → slajd-šou kreće od nje. Važi posle „Primeni“.
                Page {
                    id: wpPage
                    spacing: 0
                    readonly property bool folderMode: backend.wallpaperSource === "folder"
                    // zavisnosti: kad se promene folderi ili kategorija, liste se računaju ponovo
                    readonly property var cats: { backend.wallpaperFolders; backend.wallpaperFoldersOff; return backend.wallpaperCategories() }
                    readonly property var images: { backend.wallpaperFolders; backend.wallpaperFoldersOff; backend.wallpaperCategory;
                                                    return folderMode ? backend.wallpaperImages(backend.wallpaperCategory, 600)
                                                                      : backend.wallpaperGallery(300) }
                    property var current: []
                    // šta pokazuje pregled: izabrana slika, pa ona koja je na ekranu
                    readonly property string previewPath: !folderMode ? backend.wallpaperPath
                        : (backend.wallpaperPick !== "" ? backend.wallpaperPick : (current.length > 0 ? current[0] : (images.length > 0 ? images[0] : "")))
                    readonly property bool previewPending: folderMode ? backend.wallpaperPick !== "" : backend.dirty
                    Timer {
                        interval: 2000; repeat: true; triggeredOnStart: true
                        running: wpPage.visible
                        onTriggered: wpPage.current = backend.currentWallpapers()
                    }
                    function fileName(p) { return p.split("/").pop() }

                    Heading { text: qsTr("Desktop wallpaper") }
                    ScrollView {
                        id: wpScroll
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        contentWidth: availableWidth
                        clip: true
                        ColumnLayout {
                            width: wpScroll.availableWidth - 4
                            spacing: 14

                            // ── pregled + podešavanja ──
                            Card {
                                Layout.fillWidth: true
                                implicitHeight: hero.implicitHeight + 32
                                GridLayout {
                                    id: hero
                                    anchors { fill: parent; margins: 16 }
                                    columns: width > 640 ? 2 : 1
                                    columnSpacing: 24
                                    rowSpacing: 16

                                    // umanjen monitor
                                    ColumnLayout {
                                        Layout.alignment: Qt.AlignTop | Qt.AlignHCenter
                                        spacing: 0
                                        Rectangle {
                                            id: monitor
                                            objectName: "wallpaperPreview"
                                            Layout.preferredWidth: 300
                                            Layout.preferredHeight: 188
                                            radius: 8
                                            color: "#111318"
                                            Rectangle {
                                                id: screenArea
                                                anchors { fill: parent; margins: 6 }
                                                radius: 4
                                                color: backend.wallpaperColor
                                                clip: true
                                                Image {
                                                    anchors.fill: parent
                                                    source: wpPage.previewPath !== "" ? "file://" + wpPage.previewPath : ""
                                                    asynchronous: true
                                                    cache: true
                                                    // isto kao WM: fill seče, scale razvlači, max uklapa, center bez skaliranja, tile ponavlja
                                                    fillMode: ({ fill: Image.PreserveAspectCrop, scale: Image.Stretch, max: Image.PreserveAspectFit,
                                                                 center: Image.Pad, tile: Image.Tile })[backend.wallpaperMode] ?? Image.PreserveAspectCrop
                                                    // center/tile: slika u razmeri ~1:6 kao 1920 px ekran na 300 px pregledu
                                                    sourceSize: backend.wallpaperMode === "center" || backend.wallpaperMode === "tile"
                                                                ? Qt.size(screenArea.width * 0.55, 0) : Qt.size(600, 400)
                                                }
                                                Label {
                                                    anchors.centerIn: parent
                                                    visible: wpPage.previewPath === ""
                                                    text: qsTr("No wallpaper — the WM leaves the background alone")
                                                    color: "#c8ccd4"; font.pixelSize: 12
                                                    width: parent.width - 24; wrapMode: Text.WordWrap
                                                    horizontalAlignment: Text.AlignHCenter
                                                }
                                            }
                                        }
                                        Rectangle { Layout.alignment: Qt.AlignHCenter; width: 40; height: 16; color: "#1c1f26" }
                                        Rectangle { Layout.alignment: Qt.AlignHCenter; width: 120; height: 6; radius: 3; color: "#1c1f26" }
                                        Label {
                                            Layout.topMargin: 10
                                            Layout.preferredWidth: 300
                                            horizontalAlignment: Text.AlignHCenter
                                            elide: Text.ElideMiddle
                                            text: wpPage.previewPath === "" ? "" : wpPage.fileName(wpPage.previewPath)
                                            color: root.cFg; font.bold: true
                                        }
                                        Label {
                                            Layout.preferredWidth: 300
                                            horizontalAlignment: Text.AlignHCenter
                                            text: wpPage.previewPath === "" ? "" : wpPage.previewPending ? qsTr("Selected — \"Apply\" puts it on screen")
                                                                                                         : qsTr("On screen now")
                                            color: wpPage.previewPending ? root.cAccent : root.cDim
                                            font.pixelSize: 12
                                        }
                                    }

                                    // podešavanja
                                    GridLayout {
                                        Layout.fillWidth: true
                                        Layout.alignment: Qt.AlignTop
                                        columns: 2
                                        columnSpacing: 14
                                        rowSpacing: 10

                                        Label { text: qsTr("Source"); color: root.cDim }
                                        Rectangle {          // segmentno dugme: dva izbora u jednom okviru
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: 380
                                            implicitHeight: 38
                                            radius: 8
                                            color: root.cBg
                                            border.color: root.cBorder
                                            Row {
                                                anchors { fill: parent; margins: 3 }
                                                Repeater {
                                                    model: [{ v: "image", t: qsTr("Single image") }, { v: "folder", t: qsTr("From folders") }]
                                                    Rectangle {
                                                        required property var modelData
                                                        readonly property bool on: backend.wallpaperSource === modelData.v
                                                        width: (parent.width) / 2; height: parent.height
                                                        radius: 6
                                                        color: on ? root.cAccent : (segMa.containsMouse ? root.cAlt : "transparent")
                                                        Label {
                                                            anchors.centerIn: parent
                                                            text: modelData.t
                                                            color: on ? root.cOnAccent : root.cFg
                                                            font.bold: on
                                                        }
                                                        MouseArea {
                                                            id: segMa
                                                            anchors.fill: parent
                                                            hoverEnabled: true
                                                            cursorShape: Qt.PointingHandCursor
                                                            onClicked: backend.wallpaperSource = modelData.v
                                                        }
                                                    }
                                                }
                                            }
                                        }

                                        Label { text: qsTr("Fit"); color: root.cDim }
                                        CardCombo {
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: 380
                                            textRole: "label"; valueRole: "value"
                                            model: [
                                                { label: qsTr("Fill"), value: "fill" },
                                                { label: qsTr("Stretch"), value: "scale" },
                                                { label: qsTr("Fit (max)"), value: "max" },
                                                { label: qsTr("Center"), value: "center" },
                                                { label: qsTr("Tile"), value: "tile" }
                                            ]
                                            currentIndex: { count; return Math.max(0, indexOfValue(backend.wallpaperMode)) }
                                            onActivated: backend.wallpaperMode = currentValue
                                        }

                                        Label { text: qsTr("Background color"); color: root.cDim }
                                        RowLayout {
                                            spacing: 6
                                            Repeater {
                                                model: ["#000000", "#1a1b26", "#2e3440", "#3b4252", "#5e81ac", "#d8dee9", "#ffffff"]
                                                Rectangle {
                                                    required property string modelData
                                                    width: 24; height: 24; radius: 12
                                                    color: modelData
                                                    border.width: backend.wallpaperColor.toLowerCase() === modelData ? 3 : 1
                                                    border.color: backend.wallpaperColor.toLowerCase() === modelData ? root.cAccent : root.cBorder
                                                    MouseArea {
                                                        anchors.fill: parent
                                                        cursorShape: Qt.PointingHandCursor
                                                        onClicked: backend.wallpaperColor = parent.modelData
                                                    }
                                                }
                                            }
                                            Field {
                                                Layout.preferredWidth: 92
                                                text: backend.wallpaperColor
                                                onEditingFinished: { backend.wallpaperColor = text; text = Qt.binding(() => backend.wallpaperColor) }
                                            }
                                        }

                                        Label { text: qsTr("Folders"); color: root.cDim }
                                        Rectangle {          // padajući meni: folderi sa uključi/isključi, dodaj, ukloni
                                            id: foldersBox
                                            objectName: "wallpaperFoldersBox"
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: 380
                                            implicitHeight: 36
                                            radius: 7
                                            color: root.cBg
                                            border.color: foldersPopup.visible || fbMa.containsMouse ? root.cAccent : root.cBorder
                                            readonly property int onCount: { backend.wallpaperFoldersOff; return backend.wallpaperFolders.filter((f, i) => backend.wallpaperFolderOn(i)).length }
                                            Label {
                                                anchors { verticalCenter: parent.verticalCenter; left: parent.left; leftMargin: 12; right: arrow.left; rightMargin: 8 }
                                                text: backend.wallpaperFolders.length === 0 ? qsTr("No folders — add one")
                                                      : foldersBox.onCount === backend.wallpaperFolders.length ? qsTr("%n folder(s)", "", backend.wallpaperFolders.length)
                                                      : qsTr("%1 of %2 folders on").arg(foldersBox.onCount).arg(backend.wallpaperFolders.length)
                                                color: backend.wallpaperFolders.length === 0 ? root.cDim : root.cFg
                                                elide: Text.ElideRight
                                            }
                                            Label { id: arrow; anchors.verticalCenter: parent.verticalCenter; anchors.right: parent.right; anchors.rightMargin: 12; text: "▾"; color: root.cDim }
                                            MouseArea { id: fbMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: foldersPopup.open() }
                                            Popup {
                                                id: foldersPopup
                                                objectName: "wallpaperFoldersPopup"
                                                y: foldersBox.height + 4
                                                width: Math.max(foldersBox.width, 500)
                                                x: foldersBox.width - width          // poravnat desno: ne izlazi iz prozora
                                                padding: 6
                                                background: Rectangle { color: root.cBg; radius: 9; border.color: root.cBorder }
                                                contentItem: ColumnLayout {
                                                    spacing: 2
                                                    Label {
                                                        visible: backend.wallpaperFolders.length > 0
                                                        Layout.margins: 8; Layout.bottomMargin: 2
                                                        text: qsTr("Switched-off folders stay on the list but their pictures are not used.")
                                                        color: root.cDim; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true
                                                    }
                                                    Repeater {
                                                        model: backend.wallpaperFolders
                                                        Rectangle {
                                                            id: frow
                                                            required property string modelData
                                                            required property int index
                                                            readonly property bool on: { backend.wallpaperFoldersOff; return backend.wallpaperFolderOn(index) }
                                                            Layout.fillWidth: true
                                                            implicitHeight: 46
                                                            radius: 7
                                                            color: frowMa.containsMouse ? root.cAlt : "transparent"
                                                            MouseArea { id: frowMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                                                        onClicked: backend.setWallpaperFolderOn(frow.index, !frow.on) }
                                                            RowLayout {
                                                                anchors { fill: parent; leftMargin: 10; rightMargin: 4 }
                                                                spacing: 10
                                                                Rectangle {          // kvadratić za uključi/isključi
                                                                    implicitWidth: 20; implicitHeight: 20; radius: 5
                                                                    color: frow.on ? root.cAccent : "transparent"
                                                                    border.color: frow.on ? root.cAccent : root.cDim
                                                                    border.width: 1.5
                                                                    Label { anchors.centerIn: parent; visible: frow.on; text: "✓"; color: root.cOnAccent; font.bold: true; font.pixelSize: 13 }
                                                                }
                                                                ColumnLayout {
                                                                    Layout.fillWidth: true
                                                                    spacing: 0
                                                                    Label { Layout.fillWidth: true; text: frow.modelData.split("/").filter(x => x !== "").pop() || "/"
                                                                            color: frow.on ? root.cFg : root.cDim; font.bold: true; elide: Text.ElideRight }
                                                                    Label { Layout.fillWidth: true; text: frow.modelData; color: root.cDim; font.pixelSize: 11; elide: Text.ElideMiddle }
                                                                }
                                                                Label { text: qsTr("%n picture(s)", "", backend.imageCount(frow.modelData)); color: root.cDim; font.pixelSize: 12 }
                                                                Rectangle {          // ukloni sa liste
                                                                    implicitWidth: 30; implicitHeight: 30; radius: 6
                                                                    color: rmMa.containsMouse ? Qt.rgba(root.cDanger.r, root.cDanger.g, root.cDanger.b, 0.15) : "transparent"
                                                                    Label { anchors.centerIn: parent; text: "✕"; color: rmMa.containsMouse ? root.cDanger : root.cDim }
                                                                    MouseArea { id: rmMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                                                                                ToolTip.visible: containsMouse; ToolTip.delay: 500; ToolTip.text: qsTr("Remove from the list (files are not touched)")
                                                                                onClicked: backend.removeWallpaperFolder(frow.index) }
                                                                }
                                                            }
                                                        }
                                                    }
                                                    Rectangle { visible: backend.wallpaperFolders.length > 0; Layout.fillWidth: true; Layout.topMargin: 4; Layout.bottomMargin: 4; height: 1; color: root.cBorder }
                                                    RowLayout {
                                                        Layout.fillWidth: true
                                                        Layout.margins: 4
                                                        spacing: 8
                                                        FlatButton { text: qsTr("+ Add folder…"); implicitWidth: 150; onClicked: { foldersPopup.close(); root.addWallpaperFolder() } }
                                                        FlatButton {
                                                            objectName: "addBundledWallpapers"
                                                            visible: backend.bundledWallpapers !== "" && backend.wallpaperFolders.indexOf(backend.bundledWallpapers) < 0
                                                            text: qsTr("Add WaveWM wallpapers"); implicitWidth: 200
                                                            onClicked: backend.addWallpaperFolder(backend.bundledWallpapers)
                                                        }
                                                        Item { Layout.fillWidth: true }
                                                    }
                                                }
                                            }
                                        }

                                        // --- samo „Iz foldera“ ---
                                        Label { visible: wpPage.folderMode; text: qsTr("Order"); color: root.cDim }
                                        CardCombo {
                                            visible: wpPage.folderMode
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: 380
                                            textRole: "label"; valueRole: "value"
                                            model: [{ label: qsTr("Random"), value: "random" }, { label: qsTr("In order"), value: "sequential" }]
                                            currentIndex: { count; return Math.max(0, indexOfValue(backend.wallpaperOrder)) }
                                            onActivated: backend.wallpaperOrder = currentValue
                                        }
                                        Label { visible: wpPage.folderMode; text: qsTr("Change image"); color: root.cDim }
                                        CardCombo {
                                            id: intervalBox
                                            visible: wpPage.folderMode
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: 380
                                            textRole: "label"; valueRole: "value"
                                            readonly property var base: [
                                                { label: qsTr("Never (change by hand)"), value: 0 }, { label: qsTr("every 5 minutes"), value: 5 },
                                                { label: qsTr("every 15 minutes"), value: 15 }, { label: qsTr("every 30 minutes"), value: 30 },
                                                { label: qsTr("every hour"), value: 60 }, { label: qsTr("every 3 hours"), value: 180 },
                                                { label: qsTr("every 12 hours"), value: 720 }, { label: qsTr("once a day"), value: 1440 }]
                                            // vrednost upisana ručno (npr. 45) se i dalje vidi
                                            model: base.some(o => o.value === backend.wallpaperInterval) ? base
                                                   : base.concat([{ label: qsTr("every %1 min").arg(backend.wallpaperInterval), value: backend.wallpaperInterval }])
                                            // `count`: ponovo izračunaj kad se lista napravi (model je i sam izraz)
                                            currentIndex: { count; return Math.max(0, indexOfValue(backend.wallpaperInterval)) }
                                            onActivated: backend.wallpaperInterval = currentValue
                                        }
                                        Item { visible: wpPage.folderMode; implicitWidth: 1 }
                                        Check {
                                            visible: wpPage.folderMode
                                            text: qsTr("A different image on each monitor")
                                            checked: backend.wallpaperPerMonitor
                                            onToggled: backend.wallpaperPerMonitor = checked
                                        }
                                        Item { visible: wpPage.folderMode; implicitWidth: 1 }
                                        FlatButton {
                                            visible: wpPage.folderMode
                                            text: qsTr("Next image")
                                            implicitWidth: 150
                                            enabled: !backend.dirty
                                            ToolTip.visible: hovered
                                            ToolTip.text: backend.dirty ? qsTr("\"Apply\" first") : qsTr("Shortcut: the \"Next wallpaper\" action on the Shortcuts tab")
                                            onClicked: { backend.nextWallpaper(); wpRefresh.restart() }
                                            Timer { id: wpRefresh; interval: 1500; onTriggered: wpPage.current = backend.currentWallpapers() }
                                        }

                                        // --- samo „Jedna slika“ ---
                                        Label { visible: !wpPage.folderMode; text: qsTr("Image"); color: root.cDim }
                                        Field {
                                            visible: !wpPage.folderMode
                                            Layout.fillWidth: true
                                            Layout.maximumWidth: 380
                                            text: backend.wallpaperPath
                                            placeholderText: qsTr("/path/to/image.jpg")
                                            onTextEdited: backend.wallpaperPath = text
                                        }
                                        Item { visible: !wpPage.folderMode; implicitWidth: 1 }
                                        RowLayout {
                                            visible: !wpPage.folderMode
                                            spacing: 8
                                            FlatButton { text: qsTr("Choose…"); implicitWidth: 120; onClicked: root.pickWallpaperImage() }
                                            FlatButton { text: qsTr("Remove"); implicitWidth: 100; enabled: backend.wallpaperPath !== ""; onClicked: backend.wallpaperPath = "" }
                                        }
                                    }
                                }
                            }

                            // ── galerija ──
                            RowLayout {
                                Layout.fillWidth: true
                                Layout.topMargin: 4
                                spacing: 10
                                Section { text: wpPage.folderMode ? qsTr("Pictures") : qsTr("Pick a picture"); Layout.topMargin: 0 }
                                Label {
                                    text: qsTr("%n picture(s)", "", wpPage.images.length)
                                    color: root.cDim
                                }
                                Item { Layout.fillWidth: true }
                                Label { visible: wpPage.folderMode && wpPage.cats.length > 1; text: qsTr("Category"); color: root.cDim }
                                CardCombo {
                                    visible: wpPage.folderMode && wpPage.cats.length > 1
                                    Layout.preferredWidth: 280
                                    model: wpPage.cats.map(c => c.label + "  (" + c.count + ")")
                                    currentIndex: { count; return Math.max(0, wpPage.cats.findIndex(c => c.path === backend.wallpaperCategory)) }
                                    onActivated: i => backend.wallpaperCategory = wpPage.cats[i].path
                                }
                            }
                            Hint {
                                text: wpPage.folderMode
                                      ? qsTr("Click a picture to start the slideshow with it; \"Apply\" puts it on screen. Double-click: use only this picture.")
                                      : qsTr("Click a picture to use it as the wallpaper, then \"Apply\".")
                            }
                            Flow {
                                id: thumbs
                                objectName: "wallpaperGallery"
                                Layout.fillWidth: true
                                spacing: 10
                                // sličice popunjavaju red: koliko staje od ~170 px, pa jednako razvučene (16:10)
                                readonly property int cols: Math.max(1, Math.floor((width + spacing) / (170 + spacing)))
                                readonly property real tileW: Math.floor((width - (cols - 1) * spacing) / cols)
                                Repeater {
                                    model: wpPage.images
                                    delegate: Rectangle {
                                        id: thumb
                                        required property string modelData
                                        readonly property bool isCurrent: wpPage.current.indexOf(modelData) >= 0
                                        readonly property bool isPicked: wpPage.folderMode ? backend.wallpaperPick === modelData
                                                                                         : backend.wallpaperPath === modelData
                                        objectName: "wallpaperThumb"
                                        width: thumbs.tileW; height: Math.round(thumbs.tileW * 0.625)
                                        radius: 8
                                        color: root.cAlt
                                        border.width: isPicked ? 3 : (thumbMa.containsMouse ? 2 : 1)
                                        border.color: isPicked ? root.cAccent : (thumbMa.containsMouse ? Qt.lighter(root.cBorder, 1.4) : root.cBorder)
                                        Image {
                                            anchors { fill: parent; margins: 3 }
                                            source: "file://" + thumb.modelData
                                            sourceSize: Qt.size(320, 200)
                                            fillMode: Image.PreserveAspectCrop
                                            asynchronous: true
                                            cache: true
                                            clip: true
                                        }
                                        Rectangle {           // „na ekranu“
                                            visible: thumb.isCurrent
                                            anchors { left: parent.left; bottom: parent.bottom; margins: 8 }
                                            width: onScreen.implicitWidth + 12; height: 20; radius: 10
                                            color: "#cc000000"
                                            Label { id: onScreen; anchors.centerIn: parent; text: qsTr("On screen"); color: "white"; font.pixelSize: 11 }
                                        }
                                        Rectangle {           // izabrana
                                            visible: thumb.isPicked
                                            anchors { right: parent.right; top: parent.top; margins: 8 }
                                            width: 24; height: 24; radius: 12
                                            color: root.cAccent
                                            Label { anchors.centerIn: parent; text: "✓"; color: root.cOnAccent; font.bold: true }
                                        }
                                        MouseArea {
                                            id: thumbMa
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: backend.pickWallpaperImage(thumb.modelData)
                                            onDoubleClicked: backend.useWallpaperImage(thumb.modelData)
                                            ToolTip.visible: containsMouse
                                            ToolTip.delay: 600
                                            ToolTip.text: wpPage.fileName(thumb.modelData)
                                        }
                                    }
                                }
                            }
                            // prazno stanje
                            Card {
                                visible: wpPage.images.length === 0
                                Layout.fillWidth: true
                                implicitHeight: 120
                                ColumnLayout {
                                    anchors.centerIn: parent
                                    spacing: 8
                                    Label {
                                        Layout.alignment: Qt.AlignHCenter
                                        text: wpPage.folderMode ? qsTr("No images in the chosen folders") : qsTr("No pictures to pick from yet")
                                        color: root.cDim
                                    }
                                    FlatButton {
                                        Layout.alignment: Qt.AlignHCenter
                                        text: wpPage.folderMode || backend.wallpaperFolders.length === 0 ? qsTr("Add folder…") : qsTr("Choose…")
                                        implicitWidth: 150
                                        onClicked: wpPage.folderMode || backend.wallpaperFolders.length === 0 ? root.addWallpaperFolder() : root.pickWallpaperImage()
                                    }
                                }
                            }
                            Item { implicitHeight: 4 }
                        }
                    }
                }

                // ===== Font =====
                Page {
                    Heading { text: qsTr("Font") }
                    Hint { text: qsTr("Used for window titles and GTK applications. Empty means the theme's font; size 0 means the theme's size. Recommended: Inter.") }
                    RowLayout {
                        Label { text: qsTr("Family"); color: root.cFg; Layout.preferredWidth: 90 }
                        ComboBox {
                            Layout.preferredWidth: 340
                            // indeks iz niza (ne find()): find() se izvrši prije punjenja modela i ostane 0
                            model: [qsTr("(from theme)")].concat(root.withCurrent(backend.fontFamilies, backend.fontFamily))
                            currentIndex: backend.fontFamily === "" ? 0 : 1 + root.withCurrent(backend.fontFamilies, backend.fontFamily).indexOf(backend.fontFamily)
                            onActivated: backend.fontFamily = currentIndex === 0 ? "" : currentText
                        }
                    }
                    RowLayout {
                        Label { text: qsTr("Size"); color: root.cFg; Layout.preferredWidth: 90 }
                        SpinBox {
                            from: 0; to: 320; stepSize: 5
                            editable: true
                            value: Math.round(backend.fontSize * 10)
                            textFromValue: function (v) { return v === 0 ? qsTr("from theme") : (v / 10).toFixed(1) }
                            valueFromText: function (s) { return Math.round(parseFloat(s) * 10) || 0 }
                            onValueModified: backend.fontSize = value / 10
                        }
                    }
                    Card {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 72
                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: 10
                            radius: 6
                            gradient: Gradient {
                                GradientStop { position: 0; color: root.t.top !== undefined ? root.t.top : root.cAlt }
                                GradientStop { position: 1; color: root.t.bottom !== undefined ? root.t.bottom : root.cAlt }
                            }
                            Label {
                                anchors.centerIn: parent
                                text: qsTr("Window title — The quick brown fox")
                                color: root.t.text !== undefined ? root.t.text : root.cFg
                                font.family: backend.fontFamily !== "" ? backend.fontFamily : Qt.application.font.family
                                font.pointSize: backend.fontSize > 0 ? backend.fontSize : 10.5
                            }
                        }
                    }
                    Check {
                        text: qsTr("Tune font rendering (sharpness and weight, like on Ubuntu)")
                        checked: backend.fontRender
                        onToggled: backend.fontRender = checked
                    }
                    GridLayout {
                        columns: 2
                        columnSpacing: 14
                        rowSpacing: 8
                        enabled: backend.fontRender
                        opacity: enabled ? 1 : 0.45
                        Label { text: qsTr("Antialiasing"); color: root.cFg }
                        Check { checked: backend.fontAntialias; onToggled: backend.fontAntialias = checked }
                        Label { text: qsTr("Hinting"); color: root.cFg }
                        ComboBox {
                            Layout.preferredWidth: 260
                            textRole: "t"; valueRole: "v"
                            model: root.hintOpts
                            currentIndex: root.optIndex(root.hintOpts, backend.fontHinting)
                            onActivated: backend.fontHinting = currentValue
                        }
                        Label { text: qsTr("Subpixel order"); color: root.cFg }
                        ComboBox {
                            Layout.preferredWidth: 260
                            textRole: "t"; valueRole: "v"
                            model: root.subpixelOpts
                            currentIndex: root.optIndex(root.subpixelOpts, backend.fontSubpixel)
                            onActivated: backend.fontSubpixel = currentValue
                        }
                        Label { text: qsTr("LCD filter"); color: root.cFg }
                        ComboBox {
                            Layout.preferredWidth: 260
                            textRole: "t"; valueRole: "v"
                            model: root.lcdOpts
                            currentIndex: root.optIndex(root.lcdOpts, backend.fontLcdFilter)
                            onActivated: backend.fontLcdFilter = currentValue
                        }
                        Label { text: qsTr("DPI"); color: root.cFg }
                        SpinBox {
                            from: 0; to: 480; stepSize: 6
                            editable: true
                            value: backend.fontDpi
                            textFromValue: function (v) { return v === 0 ? qsTr("leave") : v }
                            valueFromText: function (s) { return parseInt(s) || 0 }
                            onValueModified: backend.fontDpi = value
                        }
                    }
                    Hint { text: qsTr("Written to fontconfig, Xft and GTK. GTK applications pick up the change live (XSETTINGS), Qt applications after a restart.") }
                    Item { Layout.fillHeight: true }
                }

                // ===== Miš =====
                Page {
                    Heading { text: qsTr("Mouse & Touchpad") }
                    Hint { text: qsTr("Configured through xinput (libinput). If you turn the first option off, the WM doesn't touch mouse settings and the system ones apply.") }
                    Check {
                        text: qsTr("Apply these settings at every start")
                        checked: backend.mouseApply
                        onToggled: backend.mouseApply = checked
                    }
                    ColumnLayout {
                        enabled: backend.mouseApply
                        opacity: enabled ? 1 : 0.45
                        spacing: 14
                        RowLayout {
                            Label { text: qsTr("Pointer speed"); color: root.cFg; Layout.preferredWidth: 160 }
                            Slider {
                                Layout.preferredWidth: 320
                                from: -1; to: 1; stepSize: 0.05
                                value: backend.mouseSpeed
                                onMoved: backend.mouseSpeed = value
                            }
                            Label { text: backend.mouseSpeed.toFixed(2); color: root.cDim }
                        }
                        Check {
                            text: qsTr("Natural scrolling (reversed)")
                            checked: backend.naturalScroll
                            onToggled: backend.naturalScroll = checked
                        }
                        Check {
                            text: qsTr("Left-handed (swap buttons)")
                            checked: backend.leftHanded
                            onToggled: backend.leftHanded = checked
                        }
                        Check {
                            text: qsTr("Tap to click (touchpad)")
                            checked: backend.tapToClick
                            onToggled: backend.tapToClick = checked
                        }
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Kursor =====
                Page {
                    Heading { text: qsTr("Cursor") }
                    Hint { text: qsTr("Applies to the WM right away (the arrow on the desktop, resize cursors). Running applications pick it up after a restart.") }
                    RowLayout {
                        Label { text: qsTr("Theme"); color: root.cFg; Layout.preferredWidth: 90 }
                        ComboBox {
                            Layout.preferredWidth: 300
                            // indeks iz niza (ne find()): find() se izvrši prije punjenja modela i ostane 0
                            model: [qsTr("(system)")].concat(root.withCurrent(backend.cursorThemes, backend.cursorTheme))
                            currentIndex: backend.cursorTheme === "" ? 0 : 1 + root.withCurrent(backend.cursorThemes, backend.cursorTheme).indexOf(backend.cursorTheme)
                            onActivated: backend.cursorTheme = currentIndex === 0 ? "" : currentText
                        }
                    }
                    RowLayout {
                        Label { text: qsTr("Size"); color: root.cFg; Layout.preferredWidth: 90 }
                        SpinBox {
                            from: 0; to: 96; stepSize: 8
                            value: backend.cursorSize
                            textFromValue: function (v) { return v === 0 ? qsTr("system") : v }
                            valueFromText: function (s) { return parseInt(s) || 0 }
                            onValueModified: backend.cursorSize = value
                        }
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Tastatura =====
                Page {
                    Heading { text: qsTr("Keyboard layout") }
                    Hint { text: qsTr("Set with setxkbmap at every WM start and on \"Apply\". If you turn the first option off, the WM doesn't touch the keyboard and the system layout applies.") }
                    Check {
                        text: qsTr("Apply these settings")
                        checked: backend.keyboardApply
                        onToggled: backend.keyboardApply = checked
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        enabled: backend.keyboardApply
                        opacity: enabled ? 1 : 0.45
                        spacing: 10
                        Label { text: qsTr("Layouts (the first one is the default)"); color: root.cFg; font.bold: true }
                        Repeater {
                            model: backend.keyboardLayouts
                            delegate: Card {
                                id: kbRow
                                required property string modelData
                                required property int index
                                Layout.fillWidth: true
                                Layout.preferredHeight: 48
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 14
                                    anchors.rightMargin: 8
                                    spacing: 8
                                    Label { text: kbRow.index + 1; color: root.cDim; Layout.preferredWidth: 18 }
                                    Label { text: root.layoutName(kbRow.modelData) + "  (" + kbRow.modelData + ")"; color: root.cFg; Layout.fillWidth: true; elide: Text.ElideRight }
                                    ComboBox {
                                        Layout.preferredWidth: 230
                                        textRole: "name"
                                        model: backend.variantChoices(kbRow.modelData)
                                        currentIndex: root.indexOfCode(model, backend.keyboardVariants[kbRow.index])
                                        onActivated: backend.setKeyboardVariant(kbRow.index, model[currentIndex].code)
                                    }
                                    FlatButton { text: "↑"; implicitWidth: 36; enabled: kbRow.index > 0; onClicked: backend.moveKeyboardLayout(kbRow.index, -1) }
                                    FlatButton { text: "↓"; implicitWidth: 36; enabled: kbRow.index < backend.keyboardLayouts.length - 1; onClicked: backend.moveKeyboardLayout(kbRow.index, 1) }
                                    FlatButton { text: "✕"; implicitWidth: 36; enabled: backend.keyboardLayouts.length > 1; onClicked: backend.removeKeyboardLayout(kbRow.index) }
                                }
                            }
                        }
                        RowLayout {
                            ComboBox {
                                id: addLayout
                                Layout.preferredWidth: 360
                                textRole: "label"
                                model: backend.layoutChoices.map(function (l) { return { label: l.name + "  (" + l.code + ")", code: l.code } })
                                displayText: qsTr("Add layout…")
                                currentIndex: -1
                            }
                            FlatButton {
                                text: qsTr("Add")
                                enabled: addLayout.currentIndex >= 0
                                onClicked: { backend.addKeyboardLayout(addLayout.model[addLayout.currentIndex].code); addLayout.currentIndex = -1 }
                            }
                        }
                        RowLayout {
                            Layout.topMargin: 6
                            Label { text: qsTr("Switch layouts with"); color: root.cFg; Layout.preferredWidth: 160 }
                            ComboBox {
                                Layout.preferredWidth: 260
                                textRole: "name"
                                model: backend.toggleChoices
                                currentIndex: root.indexOfCode(model, backend.keyboardToggle)
                                onActivated: backend.keyboardToggle = model[currentIndex].code
                            }
                        }
                        Check {
                            text: qsTr("Caps Lock acts as Escape")
                            checked: backend.keyboardCapsEscape
                            onToggled: backend.keyboardCapsEscape = checked
                        }
                        Field { Layout.fillWidth: true; placeholderText: qsTr("Try typing here (after \"Apply\")") }
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Prečice =====
                Page {
                    id: scPage
                    property string editing: ""       // kombinacija koja se menja; "" = nova prečica
                    property string combo: ""         // snimljena kombinacija
                    property bool recording: false
                    property string error: ""
                    readonly property string kind: backend.builtinActions[kindBox.currentIndex].kind
                    readonly property bool needsArg: kind === "exec" || kind === "workspace" || kind === "moveto"
                    function actionString() {
                        if (!needsArg) return kind
                        return kind + ":" + argField.text.trim()
                    }
                    function reset() {
                        editing = ""; combo = ""; recording = false; error = ""
                        argField.text = ""; kindBox.currentIndex = 0
                    }
                    function edit(row) {
                        const p = backend.actionParts(row.action)
                        editing = row.combo; combo = row.combo; error = ""; recording = false
                        for (let i = 0; i < backend.builtinActions.length; ++i)
                            if (backend.builtinActions[i].kind === p.kind) kindBox.currentIndex = i
                        argField.text = p.arg
                    }
                    function save() {
                        const a = actionString()
                        error = editing === ""
                                ? backend.setShortcut(combo, a)
                                : backend.replaceShortcut(editing, combo, a)
                        if (error === "") reset()
                    }
                    Heading { text: qsTr("Keyboard shortcuts") }
                    Hint { text: qsTr("For example Win+B starts the browser, Win+F the file manager. Your shortcuts override the defaults. Changes apply after \"Apply\".") }
                    Card {
                        Layout.fillWidth: true
                        Layout.preferredHeight: scCol.implicitHeight + 24
                        ColumnLayout {
                            id: scCol
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 8
                            Label {
                                text: scPage.editing === "" ? qsTr("New shortcut") : qsTr("Edit shortcut")
                                color: root.cFg; font.bold: true
                            }
                            RowLayout {
                                spacing: 8
                                Button {
                                    id: recBtn
                                    Layout.preferredWidth: 220
                                    focusPolicy: Qt.StrongFocus
                                    text: scPage.recording ? qsTr("Press a key combination…")
                                          : (scPage.combo === "" ? qsTr("Click and press the keys") : backend.displayCombo(scPage.combo))
                                    onClicked: { scPage.recording = true; forceActiveFocus() }
                                    onActiveFocusChanged: if (!activeFocus) scPage.recording = false
                                    Keys.onPressed: (event) => {
                                        if (!scPage.recording) return
                                        if (event.key === Qt.Key_Escape) { scPage.recording = false; event.accepted = true; return }
                                        const c = backend.comboFromKey(event.key, event.modifiers)
                                        if (c !== "") { scPage.combo = c; scPage.recording = false; scPage.error = "" }
                                        event.accepted = true      // Win+X ne sme da stigne do Qt-a kao običan taster
                                    }
                                }
                                ComboBox {
                                    id: kindBox
                                    Layout.preferredWidth: 220
                                    model: backend.builtinActions
                                    textRole: "label"
                                }
                                Field {
                                    id: argField
                                    Layout.fillWidth: true
                                    visible: scPage.needsArg
                                    placeholderText: scPage.kind === "exec" ? qsTr("command, e.g. firefox") : qsTr("workspace number")
                                    onAccepted: saveBtn.clicked()
                                }
                                ComboBox {
                                    Layout.preferredWidth: 60
                                    visible: scPage.kind === "exec"
                                    model: backend.installedApps
                                    textRole: "name"
                                    displayText: "▾"
                                    currentIndex: -1
                                    onActivated: { argField.text = model[currentIndex].exec; currentIndex = -1 }
                                }
                            }
                            RowLayout {
                                spacing: 8
                                PrimaryButton {
                                    id: saveBtn
                                    text: scPage.editing === "" ? qsTr("Add") : qsTr("Save")
                                    implicitWidth: 100
                                    enabled: scPage.combo !== "" && (!scPage.needsArg || argField.text.trim() !== "")
                                    onClicked: scPage.save()
                                }
                                FlatButton {
                                    text: qsTr("Cancel"); implicitWidth: 100
                                    visible: scPage.editing !== "" || scPage.combo !== ""
                                    onClicked: scPage.reset()
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: scPage.error
                                    color: "#e5484d"
                                    wrapMode: Text.WordWrap
                                    visible: scPage.error !== ""
                                }
                            }
                        }
                    }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        ColumnLayout {
                            width: parent.width
                            spacing: 6
                            Repeater {
                                model: backend.shortcuts
                                delegate: Card {
                                    id: scRow
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 46
                                    opacity: modelData.disabled ? 0.5 : 1
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14
                                        anchors.rightMargin: 8
                                        spacing: 10
                                        Label {
                                            text: scRow.modelData.display
                                            color: root.cAccent; font.bold: true
                                            Layout.preferredWidth: 190
                                            elide: Text.ElideRight
                                        }
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 0
                                            Label {
                                                text: scRow.modelData.label
                                                color: root.cFg; Layout.fillWidth: true; elide: Text.ElideRight
                                                font.strikeout: scRow.modelData.disabled
                                            }
                                            Label {
                                                visible: scRow.modelData.overrides !== ""
                                                text: qsTr("replaces: ") + scRow.modelData.overrides
                                                color: root.cDim; font.pixelSize: 11
                                            }
                                        }
                                        FlatButton {
                                            text: qsTr("Edit"); implicitHeight: 30; implicitWidth: 80
                                            visible: !scRow.modelData.disabled
                                            onClicked: scPage.edit(scRow.modelData)
                                        }
                                        FlatButton {
                                            // sopstvena: ukloni (vraća podrazumijevanu ako je bila); podrazumijevana: isključi
                                            visible: !scRow.modelData.disabled
                                            text: scRow.modelData.source === "custom" ? qsTr("Remove") : qsTr("Disable")
                                            implicitHeight: 30; implicitWidth: 80
                                            onClicked: scRow.modelData.source === "custom"
                                                       ? backend.removeShortcut(scRow.modelData.combo)
                                                       : backend.disableShortcut(scRow.modelData.combo)
                                        }
                                        FlatButton {
                                            visible: scRow.modelData.disabled
                                            text: qsTr("Revert"); implicitHeight: 30; implicitWidth: 80
                                            onClicked: backend.removeShortcut(scRow.modelData.combo)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // ===== Prozori =====
                Page {
                    Heading { text: qsTr("Window behavior") }
                    Hint { text: qsTr("Applies right after \"Apply\". Overrides [general] in config.toml.") }
                    Check {
                        text: qsTr("Focus follows the mouse (the window under the pointer gets focus)")
                        checked: backend.focusFollowsMouse
                        onToggled: backend.focusFollowsMouse = checked
                    }
                    Check {
                        text: qsTr("Clicking a window focuses and raises it")
                        checked: backend.clickToFocus
                        onToggled: backend.clickToFocus = checked
                    }
                    Check {
                        text: qsTr("Dragging a window to a screen edge snaps it (left/right/corners); to the top maximizes it")
                        checked: backend.snapOnDrag
                        onToggled: backend.snapOnDrag = checked
                    }
                    Check {
                        text: qsTr("Right-click menu on the desktop")
                        checked: backend.rootMenu
                        onToggled: backend.rootMenu = checked
                    }
                    RowLayout {
                        Label { text: qsTr("Title bar height"); color: root.cFg; Layout.preferredWidth: 190 }
                        SpinBox {
                            from: 0; to: 64; stepSize: 2
                            editable: true
                            value: backend.titlebarHeight
                            textFromValue: function (v) { return v <= 0 ? qsTr("from theme") : v + " px" }
                            valueFromText: function (t) { return parseInt(t) || 0 }
                            onValueModified: backend.titlebarHeight = value
                        }
                    }
                    RowLayout {
                        Label { text: qsTr("Border width"); color: root.cFg; Layout.preferredWidth: 190 }
                        SpinBox {
                            from: -1; to: 8
                            value: backend.borderWidth
                            textFromValue: function (v) { return v < 0 ? qsTr("from theme") : v + " px" }
                            valueFromText: function (t) { var n = parseInt(t); return isNaN(n) ? -1 : n }
                            onValueModified: backend.borderWidth = value
                        }
                    }
                    Label { text: qsTr("Alt+Tab and runner (Alt+F2)"); color: root.cFg; font.bold: true; Layout.topMargin: 10 }
                    Check {
                        text: qsTr("Alt+Tab shows window thumbnails (otherwise only icons)")
                        checked: backend.switcherPreviews
                        onToggled: backend.switcherPreviews = checked
                    }
                    Check {
                        text: qsTr("Alt+Tab shows windows from all workspaces")
                        checked: backend.switcherAllWorkspaces
                        onToggled: backend.switcherAllWorkspaces = checked
                    }
                    Check {
                        text: qsTr("Alt+Tab groups windows of the same application (Alt+` picks among them)")
                        checked: backend.switcherGroupApps
                        onToggled: backend.switcherGroupApps = checked
                    }
                    Check {
                        text: qsTr("Short fade-in for the runner and Alt+Tab (visible with a compositor, e.g. picom)")
                        checked: backend.animations
                        onToggled: backend.animations = checked
                    }
                    Check {
                        text: qsTr("Volume and brightness bar (OSD) after media keys")
                        checked: backend.osd
                        onToggled: backend.osd = checked
                    }
                    Check {
                        text: qsTr("A new window doesn't steal focus while you type in another one (it gets an attention mark in the panel)")
                        checked: backend.focusStealing
                        onToggled: backend.focusStealing = checked
                    }
                    Check {
                        text: qsTr("Transparent windows (e.g. a terminal) stay transparent inside the frame — needs a compositor, e.g. picom")
                        checked: backend.argbFrames
                        onToggled: backend.argbFrames = checked
                    }
                    Hint { text: qsTr("Double-clicking the title maximizes, Alt + left click moves, Alt + right click resizes. Super+arrows snap a window to half the screen (change it under \"Shortcuts\"). Menu items live in ~/.config/wavewm/menu.toml.") }
                    Item { Layout.fillHeight: true }
                }

                // ===== Pravila =====
                Page {
                    id: rulesPage
                    property int editIndex: -1
                    function collect() {
                        return { cls: rClass.text, title: rTitle.text, workspace: rWs.value, width: rW.value, height: rH.value,
                                 above: rAbove.currentIndex, sticky: rSticky.currentIndex, titlebar: rBar.currentIndex,
                                 maximized: rMax.currentIndex, skipTaskbar: rSkip.currentIndex }
                    }
                    function clearForm() {
                        editIndex = -1
                        rClass.text = ""; rTitle.text = ""; rWs.value = 0; rW.value = 0; rH.value = 0
                        rAbove.currentIndex = 0; rSticky.currentIndex = 0; rBar.currentIndex = 0; rMax.currentIndex = 0; rSkip.currentIndex = 0
                    }
                    function edit(i) {
                        var r = backend.rules[i]
                        editIndex = i
                        rClass.text = r.cls; rTitle.text = r.title; rWs.value = r.workspace; rW.value = r.width; rH.value = r.height
                        rAbove.currentIndex = r.above; rSticky.currentIndex = r.sticky; rBar.currentIndex = r.titlebar
                        rMax.currentIndex = r.maximized; rSkip.currentIndex = r.skipTaskbar
                    }
                    Heading { text: qsTr("Application rules") }
                    Hint { text: qsTr("A rule applies to windows opened after \"Apply\". The first matching rule wins, so order them from specific to general. See a window's class with: xprop WM_CLASS (then click the window); the instance name works too, case-insensitive.") }
                    Card {
                        Layout.fillWidth: true
                        Layout.preferredHeight: ruleForm.implicitHeight + 28
                        ColumnLayout {
                            id: ruleForm
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 10
                            RowLayout {
                                Layout.fillWidth: true
                                Field { id: rClass; Layout.fillWidth: true; placeholderText: qsTr("Class or name, e.g. steam") }
                                Field { id: rTitle; Layout.fillWidth: true; placeholderText: qsTr("Part of the title (optional)") }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 10
                                Label { text: qsTr("Workspace"); color: root.cFg }
                                SpinBox {
                                    id: rWs
                                    from: 0; to: Math.max(1, backend.workspaceCount)
                                    textFromValue: function (v) { return v <= 0 ? qsTr("leave") : String(v) }
                                    valueFromText: function (t) { return parseInt(t) || 0 }
                                }
                                Label { text: qsTr("Size"); color: root.cFg; Layout.leftMargin: 14 }
                                SpinBox {
                                    id: rW
                                    from: 0; to: 16000; stepSize: 10; editable: true
                                    textFromValue: function (v) { return v <= 0 ? qsTr("leave") : String(v) }
                                    valueFromText: function (t) { return parseInt(t) || 0 }
                                }
                                Label { text: "×"; color: root.cDim }
                                SpinBox {
                                    id: rH
                                    from: 0; to: 16000; stepSize: 10; editable: true
                                    textFromValue: function (v) { return v <= 0 ? qsTr("leave") : String(v) }
                                    valueFromText: function (t) { return parseInt(t) || 0 }
                                }
                                Item { Layout.fillWidth: true }
                            }
                            GridLayout {
                                Layout.fillWidth: true
                                columns: 6
                                columnSpacing: 10
                                rowSpacing: 8
                                Label { text: qsTr("Always on top"); color: root.cFg }
                                ComboBox { id: rAbove; model: root.triOpts; Layout.fillWidth: true }
                                Label { text: qsTr("On all workspaces"); color: root.cFg }
                                ComboBox { id: rSticky; model: root.triOpts; Layout.fillWidth: true }
                                Label { text: qsTr("Title bar"); color: root.cFg }
                                ComboBox { id: rBar; model: root.triOpts; Layout.fillWidth: true }
                                Label { text: qsTr("Maximized"); color: root.cFg }
                                ComboBox { id: rMax; model: root.triOpts; Layout.fillWidth: true }
                                Label { text: qsTr("Hidden from panel"); color: root.cFg }
                                ComboBox { id: rSkip; model: root.triOpts; Layout.fillWidth: true }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                Item { Layout.fillWidth: true }
                                FlatButton {
                                    visible: rulesPage.editIndex >= 0
                                    text: qsTr("Cancel")
                                    onClicked: rulesPage.clearForm()
                                }
                                PrimaryButton {
                                    text: rulesPage.editIndex >= 0 ? qsTr("Save changes") : qsTr("Add rule")
                                    implicitWidth: 150
                                    enabled: rClass.text.trim() !== "" || rTitle.text.trim() !== ""
                                    onClicked: {
                                        var ok = rulesPage.editIndex >= 0 ? backend.updateRule(rulesPage.editIndex, rulesPage.collect())
                                                                          : backend.addRule(rulesPage.collect())
                                        if (ok) rulesPage.clearForm()
                                    }
                                }
                            }
                        }
                    }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        ColumnLayout {
                            width: parent.width
                            spacing: 6
                            Label {
                                visible: backend.rules.length === 0
                                text: qsTr("No rules.")
                                color: root.cDim
                            }
                            Repeater {
                                model: backend.rules
                                delegate: Card {
                                    id: ruleRow
                                    required property var modelData
                                    required property int index
                                    readonly property var sum: root.ruleSummary(modelData)
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 58
                                    border.color: rulesPage.editIndex === index ? root.cAccent : root.cBorder
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14
                                        anchors.rightMargin: 8
                                        spacing: 6
                                        Label { text: ruleRow.index + 1; color: root.cDim; Layout.preferredWidth: 18 }
                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 2
                                            Label { text: ruleRow.sum.cond; color: root.cFg; font.bold: true; Layout.fillWidth: true; elide: Text.ElideRight }
                                            Label { text: "→ " + ruleRow.sum.act; color: root.cDim; font.pixelSize: 13; Layout.fillWidth: true; elide: Text.ElideRight }
                                        }
                                        FlatButton { text: "↑"; implicitHeight: 30; implicitWidth: 36; enabled: ruleRow.index > 0; onClicked: backend.moveRule(ruleRow.index, -1) }
                                        FlatButton { text: "↓"; implicitHeight: 30; implicitWidth: 36; enabled: ruleRow.index < backend.rules.length - 1; onClicked: backend.moveRule(ruleRow.index, 1) }
                                        FlatButton { text: qsTr("Edit"); implicitHeight: 30; implicitWidth: 80; onClicked: rulesPage.edit(ruleRow.index) }
                                        FlatButton {
                                            text: qsTr("Remove"); implicitHeight: 30; implicitWidth: 80
                                            onClicked: { rulesPage.clearForm(); backend.removeRule(ruleRow.index) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // ===== Autostart =====
                Page {
                    Heading { text: qsTr("Startup applications") }
                    Hint { text: qsTr("These programs start when the WM starts (not on \"Apply\"). Programs from config.toml are listed here but are changed in that file.") }
                    RowLayout {
                        Layout.fillWidth: true
                        ComboBox {
                            id: appPick
                            Layout.preferredWidth: 300
                            textRole: "name"
                            model: backend.installedApps
                            displayText: qsTr("Choose an installed application…")
                            currentIndex: -1
                            onActivated: { cmdField.text = model[currentIndex].exec; currentIndex = -1 }
                        }
                        Field {
                            id: cmdField
                            Layout.fillWidth: true
                            placeholderText: qsTr("or type a command, e.g. nm-applet")
                            onAccepted: addBtn.clicked()
                        }
                        PrimaryButton {
                            id: addBtn
                            text: qsTr("Add")
                            implicitWidth: 90
                            enabled: cmdField.text.trim() !== ""
                            onClicked: if (backend.addAutostart(cmdField.text)) cmdField.text = ""
                        }
                    }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        ColumnLayout {
                            width: parent.width
                            spacing: 6
                            Label {
                                visible: backend.autostartApps.length === 0 && backend.configAutostart.length === 0
                                text: qsTr("No startup applications.")
                                color: root.cDim
                            }
                            Repeater {
                                model: backend.autostartApps
                                delegate: Card {
                                    id: asRow
                                    required property string modelData
                                    required property int index
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 44
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14
                                        anchors.rightMargin: 8
                                        Label { text: asRow.modelData; color: root.cFg; Layout.fillWidth: true; elide: Text.ElideRight; font.family: "monospace" }
                                        FlatButton { text: qsTr("Remove"); implicitHeight: 30; implicitWidth: 80; onClicked: backend.removeAutostart(asRow.index) }
                                    }
                                }
                            }
                            Label {
                                visible: backend.configAutostart.length > 0
                                Layout.topMargin: 8
                                text: qsTr("From config.toml (read-only)")
                                color: root.cDim
                            }
                            Repeater {
                                model: backend.configAutostart
                                delegate: Card {
                                    id: cfgRow
                                    required property string modelData
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 40
                                    opacity: 0.7
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14
                                        Label { text: "🔒"; color: root.cDim }
                                        Label { text: cfgRow.modelData; color: root.cFg; Layout.fillWidth: true; elide: Text.ElideRight; font.family: "monospace" }
                                    }
                                }
                            }
                        }
                    }
                }

                // ===== Podrazumevani programi =====
                Page {
                    Heading { text: qsTr("Default applications") }
                    Hint { text: qsTr("What opens links, folders and files. Written to the standard ~/.config/mimeapps.list, so it applies to xdg-open, file managers, Firefox, GTK and Qt applications. Super+Enter, Super+W and Super+E open the chosen terminal, browser and file manager. The list shows applications that declare they open that kind of file.") }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        ColumnLayout {
                            width: parent.width
                            spacing: 8
                            Repeater {
                                model: backend.defaultApps
                                delegate: Card {
                                    id: daRow
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 56
                                    readonly property var cands: modelData.candidates
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14
                                        anchors.rightMargin: 10
                                        spacing: 12
                                        Image {
                                            source: "image://icons/" + daRow.modelData.icon
                                            sourceSize: Qt.size(28, 28)
                                            Layout.preferredWidth: 28
                                            Layout.preferredHeight: 28
                                        }
                                        Label {
                                            text: daRow.modelData.label
                                            color: root.cFg
                                            font.pixelSize: 15
                                            Layout.preferredWidth: 210
                                        }
                                        ComboBox {
                                            id: daBox
                                            Layout.fillWidth: true
                                            enabled: daRow.cands.length > 0
                                            model: daRow.cands
                                            textRole: "name"
                                            currentIndex: {
                                                for (let i = 0; i < daRow.cands.length; ++i)
                                                    if (daRow.cands[i].id === daRow.modelData.current) return i
                                                return -1
                                            }
                                            displayText: daRow.cands.length === 0 ? qsTr("(no installed application)")
                                                       : currentIndex < 0 ? qsTr("(not set — choose…)")
                                                       : daRow.cands[currentIndex].name
                                            delegate: ItemDelegate {
                                                required property var modelData
                                                required property int index
                                                width: daBox.width
                                                highlighted: daBox.highlightedIndex === index
                                                background: Rectangle {
                                                    radius: 6
                                                    color: parent.highlighted ? root.cBorder
                                                         : (index === daBox.currentIndex ? root.cAlt : "transparent")
                                                }
                                                contentItem: RowLayout {
                                                    spacing: 10
                                                    Image {
                                                        source: modelData.icon ? "image://icons/" + modelData.icon : ""
                                                        sourceSize: Qt.size(22, 22)
                                                        Layout.preferredWidth: 22
                                                        Layout.preferredHeight: 22
                                                    }
                                                    Label { text: modelData.name; color: root.cFg; Layout.fillWidth: true; elide: Text.ElideRight }
                                                    Label { text: modelData.id; color: root.cDim; font.pixelSize: 11 }
                                                }
                                            }
                                            onActivated: backend.setDefaultApp(daRow.modelData.key, daRow.cands[currentIndex].id)
                                        }
                                    }
                                }
                            }
                            Check {
                                Layout.topMargin: 6
                                text: qsTr("Themed administrator password dialog (wavewm-polkit) — when a program asks for administrator rights (pkexec, mounting a disk…)")
                                checked: backend.polkitAgent
                                onToggled: backend.polkitAgent = checked
                            }
                            Hint { text: qsTr("The password is checked by polkit itself (the system helper and PAM), not by this dialog. Turn it off if you use another agent (polkit-gnome, lxqt-policykit) from autostart; takes effect at the next login.") }
                        }
                    }
                }

                // ===== Meni desnog klika =====
                Page {
                    id: menuPage
                    // red koji se uređuje (-1 = dodaje se nova stavka)
                    property int editIndex: -1
                    function startEdit(i) {
                        var it = backend.menuItems[i]
                        if (it.separator || it.special) return
                        editIndex = i
                        menuLabel.text = it.label
                        menuCmd.text = it.command
                        menuCmd.forceActiveFocus()
                    }
                    function stopEdit() { editIndex = -1; menuLabel.text = ""; menuCmd.text = "" }

                    Heading { text: qsTr("Right-click menu on the desktop") }
                    Hint { text: qsTr("Click an item to edit it (e.g. another terminal), or add a new one. \"Like Openbox\" puts application categories (Graphics, Internet, Office…) with all installed applications at the top and your items below. Takes effect the next time the menu opens, after \"Apply\".") }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Label { text: qsTr("Menu style"); color: root.cFg; Layout.preferredWidth: 120 }
                        ComboBox {
                            Layout.preferredWidth: 420
                            model: [qsTr("Simple: only the items below"),
                                    qsTr("Like Openbox: application categories on top, then the items below"),
                                    qsTr("An \"Applications\" submenu with categories, then the items below")]
                            currentIndex: backend.menuStyle
                            onActivated: (i) => { menuPage.stopEdit(); backend.menuStyle = i }
                        }
                        Item { Layout.fillWidth: true }
                        FlatButton {
                            text: qsTr("Restore default menu")
                            implicitWidth: 220
                            enabled: backend.menuCustom
                            onClicked: { menuPage.stopEdit(); backend.resetMenu() }
                        }
                    }
                    Label {
                        text: backend.menuCustom ? qsTr("The menu is customized (saved in appearance.toml).") : qsTr("Using the default menu; any change customizes it.")
                        color: root.cDim
                        font.pixelSize: 12
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        ComboBox {
                            id: menuAppPick
                            Layout.preferredWidth: 240
                            textRole: "name"
                            model: backend.installedApps
                            displayText: qsTr("Choose application…")
                            currentIndex: -1
                            onActivated: { menuLabel.text = model[currentIndex].name; menuCmd.text = model[currentIndex].exec; currentIndex = -1 }
                        }
                        Field { id: menuLabel; Layout.preferredWidth: 160; placeholderText: qsTr("Name") }
                        Field {
                            id: menuCmd
                            Layout.fillWidth: true
                            placeholderText: qsTr("Command (e.g. kitty)")
                            onAccepted: menuAdd.clicked()
                        }
                        PrimaryButton {
                            id: menuAdd
                            text: menuPage.editIndex >= 0 ? qsTr("Save changes") : qsTr("Add")
                            implicitWidth: 140
                            enabled: menuLabel.text.trim() !== "" && menuCmd.text.trim() !== ""
                            onClicked: {
                                var ok = menuPage.editIndex >= 0
                                    ? backend.updateMenuItem(menuPage.editIndex, menuLabel.text, menuCmd.text)
                                    : backend.addMenuItem(menuLabel.text, menuCmd.text)
                                if (ok) menuPage.stopEdit()
                            }
                        }
                        FlatButton {
                            visible: menuPage.editIndex >= 0
                            text: qsTr("Cancel"); implicitWidth: 90
                            onClicked: menuPage.stopEdit()
                        }
                        FlatButton {
                            visible: menuPage.editIndex < 0
                            text: qsTr("Separator"); implicitWidth: 100
                            onClicked: backend.addMenuSeparator()
                        }
                    }
                    ScrollView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        contentWidth: availableWidth
                        ColumnLayout {
                            width: parent.width
                            spacing: 6
                            Repeater {
                                model: backend.menuItems
                                delegate: Card {
                                    id: mRow
                                    required property var modelData
                                    required property int index
                                    readonly property bool special: !!modelData.special
                                    readonly property bool editing: menuPage.editIndex === index
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: modelData.separator ? 38 : 44
                                    border.color: editing ? root.cAccent : root.cBorder
                                    border.width: editing ? 2 : 1
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !mRow.modelData.separator && !mRow.special
                                        cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                                        onClicked: menuPage.startEdit(mRow.index)
                                    }
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: 14
                                        anchors.rightMargin: 8
                                        Label {
                                            visible: mRow.modelData.separator
                                            text: qsTr("──── separator ────")
                                            color: root.cDim
                                            Layout.fillWidth: true
                                        }
                                        Label {
                                            visible: !mRow.modelData.separator
                                            text: (mRow.special ? "▸ " : "") + mRow.modelData.label
                                            color: mRow.special ? root.cAccent : root.cFg
                                            font.bold: true
                                            Layout.preferredWidth: mRow.special ? 380 : 180
                                            elide: Text.ElideRight
                                        }
                                        Label {
                                            visible: !mRow.modelData.separator
                                            text: mRow.modelData.command
                                            color: root.cDim
                                            Layout.fillWidth: true
                                            elide: Text.ElideRight
                                            font.family: mRow.special ? Qt.application.font.family : "monospace"
                                            font.italic: mRow.special
                                        }
                                        FlatButton { visible: !mRow.modelData.separator && !mRow.special; text: qsTr("Edit"); implicitHeight: 30; implicitWidth: 86; onClicked: menuPage.startEdit(mRow.index) }
                                        FlatButton { text: "▲"; implicitHeight: 30; implicitWidth: 40; enabled: mRow.index > 0; onClicked: { menuPage.stopEdit(); backend.moveMenuItem(mRow.index, -1) } }
                                        FlatButton { text: "▼"; implicitHeight: 30; implicitWidth: 40; enabled: mRow.index < backend.menuItems.length - 1; onClicked: { menuPage.stopEdit(); backend.moveMenuItem(mRow.index, 1) } }
                                        FlatButton { text: qsTr("Remove"); implicitHeight: 30; implicitWidth: 80; onClicked: { menuPage.stopEdit(); backend.removeMenuItem(mRow.index) } }
                                    }
                                }
                            }
                        }
                    }
                }

                // ===== Snimanje ekrana =====
                Page {
                    Heading { text: qsTr("Screenshots") }
                    Hint { text: qsTr("Print = full screen, Alt+Print = active window, Shift+Print = area with the mouse, Ctrl+Print = start/stop video recording (needs ffmpeg). Change the keys on the \"Shortcuts\" tab. From a terminal: wavewm --shot full|window|area, wavewm --record full|window|area.") }
                    RowLayout {
                        Layout.fillWidth: true
                        Label { text: qsTr("Folder"); color: root.cFg; Layout.preferredWidth: 190 }
                        Field {
                            Layout.fillWidth: true
                            text: backend.shotDir
                            placeholderText: qsTr("~/Pictures/Screenshots (default)")
                            onTextEdited: backend.shotDir = text
                        }
                        FlatButton { text: qsTr("Choose…"); onClicked: picker.pick("folder", qsTr("Choose the screenshots folder"), backend.shotDir, p => backend.shotDir = p) }
                        FlatButton { text: qsTr("Default"); implicitWidth: 140; onClicked: backend.shotDir = "" }
                    }
                    RowLayout {
                        Label { text: qsTr("Delay (seconds)"); color: root.cFg; Layout.preferredWidth: 190 }
                        SpinBox {
                            from: 0; to: 60
                            value: backend.shotDelay
                            onValueModified: backend.shotDelay = value
                        }
                    }
                    Check {
                        text: qsTr("Copy the screenshot to the clipboard (needs xclip)")
                        checked: backend.shotCopy
                        onToggled: backend.shotCopy = checked
                    }
                    Check {
                        text: qsTr("Notify when the screenshot is saved (needs notify-send)")
                        checked: backend.shotNotify
                        onToggled: backend.shotNotify = checked
                    }
                    RowLayout {
                        Label { text: qsTr("Video: frames per second"); color: root.cFg; Layout.preferredWidth: 190 }
                        SpinBox {
                            from: 5; to: 60; stepSize: 5
                            value: backend.shotFps
                            onValueModified: backend.shotFps = value
                        }
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Obavještenja =====
                Page {
                    Heading { text: qsTr("Notifications") }
                    Hint { text: qsTr("wavewm-notify shows application notifications (messages, downloads, screenshots) in your theme's colors. Hovering a card pauses it, a click opens it, × closes it, a right click just closes it. Critical notifications (e.g. battery) stay until you close them.") }
                    Check {
                        text: qsTr("Use WaveWM notifications (turn off if you prefer dunst or another daemon)")
                        checked: backend.notifyEnabled
                        onToggled: backend.notifyEnabled = checked
                    }
                    Hint { text: qsTr("While this is on, dunst and similar daemons are skipped in autostart. Switching takes effect at the next login.") }
                    ColumnLayout {
                        Layout.fillWidth: true
                        enabled: backend.notifyEnabled
                        opacity: enabled ? 1 : 0.45
                        spacing: 14
                        RowLayout {
                            Label { text: qsTr("Position"); color: root.cFg; Layout.preferredWidth: 190 }
                            Repeater {
                                model: [{ v: "top-left", t: qsTr("Top left") }, { v: "top-right", t: qsTr("Top right") },
                                        { v: "bottom-left", t: qsTr("Bottom left") }, { v: "bottom-right", t: qsTr("Bottom right") }]
                                delegate: FlatButton {
                                    required property var modelData
                                    text: modelData.t
                                    implicitWidth: 120
                                    highlighted: backend.notifyPosition === modelData.v
                                    onClicked: backend.notifyPosition = modelData.v
                                }
                            }
                        }
                        RowLayout {
                            Label { text: qsTr("Duration (seconds)"); color: root.cFg; Layout.preferredWidth: 190 }
                            SpinBox {
                                from: 0; to: 120
                                value: backend.notifyTimeout
                                onValueModified: backend.notifyTimeout = value
                            }
                            Label { text: backend.notifyTimeout === 0 ? qsTr("stay until closed") : qsTr("(+4 s if they have buttons)"); color: root.cDim }
                        }
                        RowLayout {
                            Label { text: qsTr("Maximum on screen"); color: root.cFg; Layout.preferredWidth: 190 }
                            SpinBox {
                                from: 1; to: 10
                                value: backend.notifyMax
                                onValueModified: backend.notifyMax = value
                            }
                            Label { text: qsTr("the rest wait in a queue"); color: root.cDim }
                        }
                        Check {
                            text: qsTr("Do not disturb — show only critical notifications")
                            checked: backend.notifyDnd
                            onToggled: backend.notifyDnd = checked
                        }
                        RowLayout {
                            FlatButton {
                                text: qsTr("Send a test notification")
                                implicitWidth: 240
                                onClicked: testResult.text = backend.testNotification() ? qsTr("Sent. (Changes apply after \"Apply\".)") : qsTr("Neither wavewm-notify nor notify-send was found.")
                            }
                            Label { id: testResult; color: root.cDim }
                        }
                    }
                    Hint { text: qsTr("From scripts: wavewm-notify --send \"Title\" \"Text\" [--urgency critical] [--icon name] — or notify-send. Lock the screen with Win+L (wavewm-lock).") }
                    Item { Layout.fillHeight: true }
                }

                // ===== Ekran: gašenje, zaključavanje, čuvar ekrana =====
                Page {
                    spacing: 12
                    Heading { text: qsTr("Screen") }
                    Hint { text: qsTr("Times count from the last mouse movement or key press. The X server itself blanks the screen (DPMS), so it wakes up on the first movement.") }
                    GridLayout {
                        columns: 2; columnSpacing: 14; rowSpacing: 10
                        Label { text: qsTr("Blank the screen after"); color: root.cFg }
                        MinutesBox { minutes: backend.screenBlankAfter; onPicked: m => backend.screenBlankAfter = m }
                        Label { text: qsTr("Lock after"); color: root.cFg }
                        MinutesBox { minutes: backend.screenLockAfter; onPicked: m => backend.screenLockAfter = m }
                    }
                    Check {
                        text: qsTr("Win+L also blanks the screen right away")
                        checked: backend.screenBlankOnLock
                        onToggled: backend.screenBlankOnLock = checked
                    }
                    Check {
                        text: qsTr("Don't blank or lock while a window is fullscreen (video, game)")
                        checked: backend.screenInhibitFullscreen
                        onToggled: backend.screenInhibitFullscreen = checked
                    }
                    Hint { text: qsTr("Firefox, Chromium, VLC and the like report playing video even in a window, so the screen stays on then (through wavewm-notify).") }

                    Section { text: qsTr("Screensaver") }
                    Hint { text: qsTr("Any program (e.g. your own screensaver): the WM starts it after inactivity and stops it as soon as you move the mouse or press a key. Ideally it opens a fullscreen window.") }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Field {
                            Layout.fillWidth: true
                            text: backend.screenSaverCommand
                            placeholderText: qsTr("command, e.g. ~/bin/my-saver --fullscreen")
                            onTextEdited: backend.screenSaverCommand = text
                        }
                        FlatButton {
                            text: qsTr("Try")
                            implicitWidth: 90
                            enabled: !backend.dirty && backend.screenSaverCommand !== ""
                            ToolTip.visible: hovered
                            ToolTip.text: backend.dirty ? qsTr("\"Apply\" first") : qsTr("Start it now; it stops on the first mouse movement")
                            onClicked: backend.screenAction("saver")
                        }
                    }
                    RowLayout {
                        spacing: 14
                        Label { text: qsTr("Start after"); color: root.cFg }
                        MinutesBox { minutes: backend.screenSaverAfter; onPicked: m => backend.screenSaverAfter = m }
                    }
                    RowLayout {
                        Layout.topMargin: 6
                        FlatButton { text: qsTr("Blank screen now"); implicitWidth: 160; onClicked: backend.screenAction("blank") }
                        Hint { text: qsTr("From a terminal: wavewm --screen status | blank | saver") }
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Vrijeme =====
                Page {
                    id: weatherPage
                    onVisibleChanged: if (visible) infoLabel.text = backend.weatherInfo()
                    Heading { text: qsTr("Weather") }
                    Hint { text: qsTr("Temperature and forecast (Open-Meteo, no account; needs internet and curl). The same city as in WavePanel, or your own. The weather widget is turned on under \"Widgets\".") }

                    Label { text: qsTr("Location"); color: root.cFg; font.bold: true }
                    RowLayout {
                        spacing: 8
                        FlatButton {
                            text: qsTr("Same as WavePanel"); implicitWidth: 170
                            highlighted: backend.weatherSource === "wavepanel"
                            onClicked: backend.weatherSource = "wavepanel"
                        }
                        FlatButton {
                            text: qsTr("Own city"); implicitWidth: 130
                            highlighted: backend.weatherSource === "own"
                            onClicked: backend.weatherSource = "own"
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Label {
                            text: backend.weatherSource === "own" ? qsTr("City") : qsTr("City (if WavePanel has none)")
                            color: root.cFg; Layout.preferredWidth: 190
                        }
                        Field {
                            Layout.preferredWidth: 260
                            placeholderText: qsTr("e.g. Berlin")
                            text: backend.weatherCity
                            onEditingFinished: backend.weatherCity = text
                        }
                        FlatButton { text: "°C"; implicitWidth: 56; highlighted: backend.weatherUnits === "c"; onClicked: backend.weatherUnits = "c" }
                        FlatButton { text: "°F"; implicitWidth: 56; highlighted: backend.weatherUnits === "f"; onClicked: backend.weatherUnits = "f" }
                    }
                    Label { id: infoLabel; color: root.cDim; wrapMode: Text.Wrap; Layout.fillWidth: true }
                    RowLayout {
                        FlatButton {
                            text: qsTr("Try now"); implicitWidth: 140
                            onClicked: backend.weatherTest()
                        }
                        Label {
                            text: backend.weatherResult
                            color: root.cFg
                            font.family: "monospace"
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                    }

                    Label { text: qsTr("Where it is shown"); color: root.cFg; font.bold: true; Layout.topMargin: 8 }
                    Check {
                        text: qsTr("Runner (Alt+F2): type your city or \"weather\" — \"weather Paris\" for another city")
                        checked: backend.weatherRunner
                        onToggled: backend.weatherRunner = checked
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Widgeti =====
                // Kao galerija widgeta u drugim okruženjima: gore pregled ekrana (klik na ugao = položaj kolone), ispod po
                // jedna kartica za svaki widget redom kojim stoje u koloni; podešavanja se otvaraju tek kad je widget uključen.
                Page {
                    id: widgetsPage
                    spacing: 10
                    RowLayout {
                        Layout.fillWidth: true
                        Heading { text: qsTr("Widgets"); Layout.fillWidth: true }
                        Item { Layout.fillWidth: true }
                        Label {
                            text: qsTr("%1 of %2 on").arg(root.widgetsOnCount()).arg(backend.widgetOrder.length)
                            color: root.cDim
                        }
                    }
                    ScrollView {
                        id: wgScroll
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        contentWidth: availableWidth
                        clip: true
                        ColumnLayout {
                            width: wgScroll.availableWidth - 4
                            spacing: 10

                            // ── položaj: umanjen ekran sa kolonom widgeta ──
                            Card {
                                Layout.fillWidth: true
                                implicitHeight: posInfo.implicitHeight + 28
                                RowLayout {
                                    id: posInfo
                                    anchors.fill: parent
                                    anchors.margins: 14
                                    spacing: 18
                                    Rectangle {
                                        id: miniScreen
                                        clip: true
                                        Layout.preferredWidth: 210
                                        Layout.preferredHeight: 132
                                        radius: 8
                                        color: Qt.darker(root.cBg, root.luminance(root.cBg) > 0.5 ? 1.12 : 1.35)
                                        border.color: root.cBorder
                                        readonly property bool atRight: backend.widgetPosition.indexOf("right") >= 0
                                        readonly property bool atBottom: backend.widgetPosition.indexOf("bottom") >= 0
                                        // panel
                                        Rectangle {
                                            anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 1 }
                                            height: 10; radius: 0
                                            color: Qt.rgba(root.cFg.r, root.cFg.g, root.cFg.b, 0.22)
                                        }
                                        // istaknuta četvrtina pod mišem
                                        Rectangle {
                                            visible: cornerMouse.containsMouse
                                            x: cornerMouse.mouseX < parent.width / 2 ? 4 : parent.width / 2
                                            y: cornerMouse.mouseY < parent.height / 2 ? 4 : parent.height / 2
                                            width: parent.width / 2 - 4; height: parent.height / 2 - 8
                                            radius: 6
                                            color: Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.12)
                                        }
                                        // kolona: uključeni widgeti, istim redom kao na radnoj površini; prelama se kao prava kolona
                                        Flow {
                                            flow: Flow.TopToBottom
                                            layoutDirection: miniScreen.atRight ? Qt.RightToLeft : Qt.LeftToRight
                                            spacing: 2
                                            x: 8
                                            width: miniScreen.width - 16
                                            readonly property int need: {
                                                var n = 0, o = backend.widgetOrder
                                                for (var i = 0; i < o.length; ++i) if (root.wgOn(o[i])) n += root.miniH[o[i]] + 2
                                                return n
                                            }
                                            // jedna kolona dole: prilepljena uz panel; inače od vrha
                                            height: miniScreen.height - 24
                                            y: miniScreen.atBottom && need < height ? miniScreen.height - 16 - need : 8
                                            Behavior on y { NumberAnimation { duration: 120 } }
                                            Repeater {
                                                model: backend.widgetOrder
                                                delegate: Rectangle {
                                                    required property string modelData
                                                    visible: root.wgOn(modelData)
                                                    width: 54
                                                    height: root.miniH[modelData]
                                                    radius: 3
                                                    color: Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.55)
                                                    border.color: root.cAccent
                                                }
                                            }
                                        }
                                        Label {
                                            anchors.centerIn: parent
                                            visible: root.widgetsOnCount() === 0
                                            text: qsTr("no widgets")
                                            color: root.cDim
                                            font.pixelSize: 12
                                        }
                                        MouseArea {
                                            id: cornerMouse
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: (m) => backend.widgetPosition = (m.y < height / 2 ? "top-" : "bottom-")
                                                                                     + (m.x < width / 2 ? "left" : "right")
                                        }
                                    }
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 6
                                        RowLayout {
                                            spacing: 8
                                            FlatButton {
                                                text: qsTr("Column in a corner")
                                                implicitWidth: 140
                                                highlighted: backend.widgetLayout === "column"
                                                onClicked: backend.widgetLayout = "column"
                                            }
                                            FlatButton {
                                                text: qsTr("Free (drag with the mouse)")
                                                implicitWidth: 200
                                                highlighted: backend.widgetLayout === "free"
                                                onClicked: backend.widgetLayout = "free"
                                            }
                                        }
                                        Label {
                                            text: backend.widgetLayout === "free" ? qsTr("Starting corner") : qsTr("Column position")
                                            color: root.cFg; font.bold: true; font.pixelSize: 15
                                        }
                                        Label {
                                            text: ({ "top-left": qsTr("Top left"), "top-right": qsTr("Top right"),
                                                     "bottom-left": qsTr("Bottom left"), "bottom-right": qsTr("Bottom right") })[backend.widgetPosition]
                                            color: root.cAccent
                                            font.pixelSize: 15
                                        }
                                        Hint {
                                            text: backend.widgetLayout === "free"
                                                  ? qsTr("On the desktop, hover a widget and drag it by the ⠿ handle (top right) wherever you like — the position is remembered. Widgets you haven't moved stay in a column from the chosen corner.")
                                                  : qsTr("Click a corner in the picture. Widgets stack one below another and continue in the next column when they don't fit (never under the panel). Change the order with the ▲▼ arrows on the cards.")
                                        }
                                        RowLayout {
                                            visible: backend.widgetLayout === "free"
                                            spacing: 10
                                            Label {
                                                id: movedLbl
                                                property int n: { backend.widgetLayout; return backend.movedWidgetCount() }
                                                text: n > 0 ? qsTr("Placed by hand: %1").arg(n) : qsTr("No widget has been moved yet.")
                                                color: root.cDim
                                            }
                                            FlatButton {
                                                text: qsTr("Arrange again")
                                                implicitWidth: 140
                                                enabled: movedLbl.n > 0
                                                onClicked: { backend.resetWidgetPositions(); movedLbl.n = backend.movedWidgetCount() }
                                            }
                                        }
                                    }
                                }
                            }

                            // ── kartice widgeta ──
                            Repeater {
                                model: backend.widgetOrder
                                delegate: Card {
                                    id: wcard
                                    required property string modelData
                                    required property int index
                                    readonly property bool isOn: root.wgOn(modelData)
                                    readonly property var info: root.widgetInfo[modelData]
                                    Layout.fillWidth: true
                                    implicitHeight: wcol.implicitHeight + 24
                                    border.color: isOn ? Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.7) : root.cBorder
                                    ColumnLayout {
                                        id: wcol
                                        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 12 }
                                        spacing: 10
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 12
                                            WidgetIcon { kind: wcard.modelData; active: wcard.isOn }
                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 2
                                                Label { text: wcard.info.title; color: root.cFg; font.bold: true; font.pixelSize: 15 }
                                                Label {
                                                    text: wcard.info.desc
                                                    color: root.cDim
                                                    font.pixelSize: 12
                                                    wrapMode: Text.WordWrap
                                                    Layout.fillWidth: true
                                                }
                                            }
                                            FlatButton {
                                                text: "▲"; implicitWidth: 32; implicitHeight: 30
                                                enabled: wcard.index > 0
                                                ToolTip.visible: hovered; ToolTip.text: qsTr("Move up in the column")
                                                onClicked: backend.moveWidget(wcard.modelData, -1)
                                            }
                                            FlatButton {
                                                text: "▼"; implicitWidth: 32; implicitHeight: 30
                                                enabled: wcard.index < backend.widgetOrder.length - 1
                                                ToolTip.visible: hovered; ToolTip.text: qsTr("Move down in the column")
                                                onClicked: backend.moveWidget(wcard.modelData, 1)
                                            }
                                            Check {
                                                objectName: "wgSwitch_" + wcard.modelData
                                                checked: wcard.isOn
                                                onToggled: root.setWgOn(wcard.modelData, checked)
                                            }
                                        }
                                        // podešavanja samo uključenog widgeta
                                        Loader {
                                            Layout.fillWidth: true
                                            Layout.leftMargin: 56
                                            active: wcard.isOn && sourceComponent !== null
                                            visible: active
                                            sourceComponent: ({ weather: weatherOptions, pomodoro: pomodoroOptions,
                                                                countdown: countdownOptions, note: noteOptions,
                                                                todo: todoOptions, world: worldOptions, shifts: shiftsOptions,
                                                                tea: teaOptions, quote: quoteOptions })[wcard.modelData] || null
                                        }
                                    }
                                }
                            }
                            Item { implicitHeight: 4 }
                        }
                    }

                    Component {
                        id: weatherOptions
                        RowLayout {
                            spacing: 10
                            Label {
                                Layout.fillWidth: true
                                wrapMode: Text.WordWrap
                                color: root.cFg
                                text: backend.weatherSource === "own"
                                      ? qsTr("City: %1 (own), %2").arg(backend.weatherCity || "—").arg(backend.weatherUnits === "f" ? "°F" : "°C")
                                      : qsTr("City as in WavePanel, %1").arg(backend.weatherUnits === "f" ? "°F" : "°C")
                            }
                            FlatButton {
                                text: qsTr("City and source…")
                                implicitWidth: 130
                                onClicked: root.openPage(15)
                            }
                        }
                    }
                    Component {
                        id: pomodoroOptions
                        ColumnLayout {
                            spacing: 8
                            GridLayout {
                                columns: 4
                                columnSpacing: 10
                                rowSpacing: 6
                                Label { text: qsTr("Work"); color: root.cFg }
                                SpinBox {
                                    from: 1; to: 180; editable: true; value: backend.pomodoroWork
                                    textFromValue: function (v) { return qsTr("%1 min").arg(v) }
                                    valueFromText: function (t) { return parseInt(t) || 25 }
                                    onValueModified: backend.pomodoroWork = value
                                }
                                Label { text: qsTr("Break"); color: root.cFg; Layout.leftMargin: 14 }
                                SpinBox {
                                    from: 1; to: 180; editable: true; value: backend.pomodoroBreak
                                    textFromValue: function (v) { return qsTr("%1 min").arg(v) }
                                    valueFromText: function (t) { return parseInt(t) || 5 }
                                    onValueModified: backend.pomodoroBreak = value
                                }
                                Label { text: qsTr("Long break"); color: root.cFg }
                                SpinBox {
                                    from: 1; to: 180; editable: true; value: backend.pomodoroLongBreak
                                    textFromValue: function (v) { return qsTr("%1 min").arg(v) }
                                    valueFromText: function (t) { return parseInt(t) || 15 }
                                    onValueModified: backend.pomodoroLongBreak = value
                                }
                                Label { text: qsTr("After"); color: root.cFg; Layout.leftMargin: 14 }
                                SpinBox {
                                    from: 1; to: 12; editable: true; value: backend.pomodoroRounds
                                    textFromValue: function (v) { return qsTr("%1 sessions").arg(v) }
                                    valueFromText: function (t) { return parseInt(t) || 4 }
                                    onValueModified: backend.pomodoroRounds = value
                                }
                            }
                            Hint {
                                text: qsTr("One round: %1 × %2 min of work with %3 min breaks, then a %4 min long break. Breaks start by themselves; you start the next work session with the button on the widget.")
                                      .arg(backend.pomodoroRounds).arg(backend.pomodoroWork).arg(backend.pomodoroBreak).arg(backend.pomodoroLongBreak)
                            }
                        }
                    }
                    Component {
                        id: worldOptions
                        ColumnLayout {
                            spacing: 6
                            Repeater {
                                model: backend.worldZones
                                delegate: RowLayout {
                                    required property string modelData
                                    required property int index
                                    spacing: 8
                                    Label { text: backend.worldCityName(modelData); color: root.cFg; font.bold: true; Layout.preferredWidth: 130; elide: Text.ElideRight }
                                    Label { text: backend.worldTimeNow(modelData); color: root.cDim; Layout.fillWidth: true }
                                    FlatButton { text: "▲"; implicitWidth: 30; implicitHeight: 28; enabled: index > 0; onClicked: backend.moveWorldZone(modelData, -1) }
                                    FlatButton { text: "▼"; implicitWidth: 30; implicitHeight: 28; enabled: index < backend.worldZones.length - 1; onClicked: backend.moveWorldZone(modelData, 1) }
                                    FlatButton { text: "×"; implicitWidth: 30; implicitHeight: 28; onClicked: backend.removeWorldZone(modelData) }
                                }
                            }
                            RowLayout {
                                spacing: 8
                                Layout.fillWidth: true
                                visible: backend.worldZones.length < 8
                                ComboBox {
                                    id: cityBox
                                    implicitWidth: 300
                                    implicitHeight: 36
                                    Layout.preferredWidth: 300
                                    editable: true
                                    // Basic: polje za kucanje ima svoju pozadinu (palette.base) i ivicu (palette.button)
                                    palette.base: root.cBg
                                    palette.button: root.cBorder
                                    background: Rectangle { radius: 7; color: root.cBg; border.color: cityBox.activeFocus ? root.cAccent : root.cBorder }
                                    Label {
                                        z: 5
                                        x: 10; anchors.verticalCenter: parent.verticalCenter
                                        visible: cityBox.editText === ""
                                        text: qsTr("choose or type a city…")
                                        color: root.cDim
                                    }
                                    model: backend.worldCityChoices()
                                    textRole: "label"
                                    valueRole: "zone"
                                    Component.onCompleted: currentIndex = -1
                                }
                                FlatButton {
                                    text: qsTr("Add city")
                                    implicitWidth: 110
                                    onClicked: {
                                        // izbor sa liste ili ručno upisana IANA zona (npr. "Asia/Kathmandu")
                                        var z = cityBox.currentIndex >= 0 && cityBox.editText === cityBox.currentText
                                                ? cityBox.currentValue : cityBox.editText.trim()
                                        worldErr.text = backend.addWorldZone(z) ? "" : qsTr("Unknown time zone \"%1\" (or it is already in the list).").arg(z)
                                        if (worldErr.text === "") { cityBox.currentIndex = -1; cityBox.editText = "" }
                                    }
                                }
                                Item { Layout.fillWidth: true }
                            }
                            Label { id: worldErr; visible: text !== ""; color: root.cDanger; font.pixelSize: 12 }
                            Hint { text: qsTr("Pick a city from the list or type a zone as Continent/City (e.g. Asia/Kathmandu). Up to 8 cities.") }
                        }
                    }
                    Component {
                        id: shiftsOptions
                        ColumnLayout {
                            id: shOpt
                            spacing: 10
                            // naziv i oznaka se prevode ovde (qsTranslate), pa prate promenu jezika bez ponovnog učitavanja
                            readonly property var kinds: backend.shiftKinds().map(k => ({
                                token: k.token, abbr: qsTranslate("shift", k.abbr), name: qsTranslate("wavewm", k.name),
                                color: k.color, work: k.work }))
                            function kindOf(tok) {
                                for (var i = 0; i < kinds.length; ++i) if (kinds[i].token === tok) return kinds[i]
                                return { token: tok, abbr: tok, name: tok, color: "#8a8f98", work: true }
                            }
                            // meni vrsta dana: za dan ciklusa ili za jedan dan u kalendaru
                            Menu {
                                id: kindMenu
                                property string mode: "cycle"     // "cycle" | "day"
                                property int idx: -1
                                property string iso: ""
                                property string planned: ""
                                MenuItem {
                                    visible: kindMenu.mode === "day"
                                    height: visible ? implicitHeight : 0
                                    text: qsTr("As scheduled (%1)").arg(shOpt.kindOf(kindMenu.planned).name)
                                    onTriggered: backend.setShiftOverride(kindMenu.iso, "")
                                }
                                MenuItem {
                                    visible: kindMenu.mode === "cycle"
                                    height: visible ? implicitHeight : 0
                                    text: qsTr("Today is this day of the cycle")
                                    onTriggered: backend.setShiftTodayIndex(kindMenu.idx)
                                }
                                MenuSeparator {}
                                Instantiator {
                                    model: shOpt.kinds
                                    delegate: MenuItem {
                                        id: kItem
                                        required property var modelData
                                        text: modelData.name
                                        contentItem: Row {
                                            spacing: 10
                                            leftPadding: 4
                                            Rectangle {
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: 18; height: 18; radius: 9
                                                color: kItem.modelData.color
                                                Label { anchors.centerIn: parent; text: kItem.modelData.abbr; color: "#ffffff"; font.pixelSize: 9; font.bold: true }
                                            }
                                            Label {
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: kItem.modelData.name
                                                color: kItem.highlighted ? root.cOnAccent : root.cFg
                                            }
                                        }
                                        onTriggered: kindMenu.mode === "cycle" ? backend.setCycleDay(kindMenu.idx, modelData.token)
                                                                               : backend.setShiftOverride(kindMenu.iso, modelData.token)
                                    }
                                    onObjectAdded: (i, obj) => kindMenu.insertItem(i + 3, obj)
                                    onObjectRemoved: (i, obj) => kindMenu.removeItem(obj)
                                }
                                MenuSeparator { visible: kindMenu.mode === "cycle"; height: visible ? implicitHeight : 0 }
                                MenuItem {
                                    visible: kindMenu.mode === "cycle"
                                    height: visible ? implicitHeight : 0
                                    enabled: backend.shiftCycle.length > 1
                                    text: qsTr("Remove this day from the cycle")
                                    onTriggered: backend.removeCycleDay(kindMenu.idx)
                                }
                            }

                            // 1) model rada
                            RowLayout {
                                spacing: 10
                                Label { text: qsTr("Work pattern"); color: root.cFg; font.bold: true; Layout.preferredWidth: 110 }
                                CardCombo {
                                    id: presetBox
                                    Layout.preferredWidth: 420
                                    textRole: "name"; valueRole: "id"
                                    model: [{ id: "", name: qsTr("Custom pattern") }].concat(backend.shiftPresets())
                                    currentIndex: { count; return Math.max(0, indexOfValue(backend.shiftPresetId)) }
                                    onActivated: if (currentValue !== "") backend.applyShiftPreset(currentValue)
                                }
                            }
                            Hint {
                                text: {
                                    var ps = backend.shiftPresets()
                                    for (var i = 0; i < ps.length; ++i) if (ps[i].id === backend.shiftPresetId) return ps[i].note
                                    return qsTr("Custom pattern: build the cycle below, day by day.")
                                }
                            }

                            // 2) ciklus
                            Label { text: qsTr("Cycle — click a day to change its type or to mark it as today"); color: root.cFg; font.bold: true }
                            Flow {
                                Layout.fillWidth: true
                                spacing: 6
                                Repeater {
                                    model: backend.shiftCycle
                                    delegate: Rectangle {
                                        required property string modelData
                                        required property int index
                                        readonly property bool isToday: index === backend.shiftTodayIndex
                                        objectName: "cycleDay"
                                        width: 52; height: 66; radius: 8
                                        color: isToday ? Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.15) : root.cBg
                                        border.color: isToday ? root.cAccent : root.cBorder
                                        border.width: isToday ? 2 : 1
                                        Column {
                                            anchors.centerIn: parent
                                            spacing: 2
                                            Label { anchors.horizontalCenter: parent.horizontalCenter; text: (index + 1) + "."; color: root.cDim; font.pixelSize: 10 }
                                            Rectangle {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                width: 28; height: 28; radius: 14
                                                color: shOpt.kindOf(modelData).color
                                                Label { anchors.centerIn: parent; text: shOpt.kindOf(modelData).abbr.substring(0, 2); color: "#ffffff"; font.bold: true; font.pixelSize: 12 }
                                            }
                                            Label {
                                                anchors.horizontalCenter: parent.horizontalCenter
                                                text: isToday ? qsTr("today") : ""
                                                color: root.cAccent; font.pixelSize: 10; font.bold: true
                                            }
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: { kindMenu.mode = "cycle"; kindMenu.idx = index; kindMenu.popup() }
                                        }
                                        ToolTip.visible: hov.hovered
                                        ToolTip.text: shOpt.kindOf(modelData).name
                                        HoverHandler { id: hov }
                                    }
                                }
                                Rectangle {
                                    width: 52; height: 66; radius: 8
                                    color: "transparent"
                                    border.color: root.cBorder
                                    visible: backend.shiftCycle.length < 42
                                    Label { anchors.centerIn: parent; text: "+"; color: root.cDim; font.pixelSize: 22 }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: backend.addCycleDay("O")
                                    }
                                    ToolTip.visible: addHov.hovered
                                    ToolTip.text: qsTr("Add a day to the cycle")
                                    HoverHandler { id: addHov }
                                }
                            }
                            Label {
                                visible: backend.shiftCycle.length > 0 && backend.shiftTodayIndex < 0
                                text: qsTr("Click the day that is today and choose \"Today is this day of the cycle\".")
                                color: root.cDanger; font.pixelSize: 12
                            }

                            // 3) radno vreme za vrste koje su u ciklusu
                            Label {
                                visible: timeRep.count > 0
                                text: qsTr("Working hours")
                                color: root.cFg; font.bold: true
                            }
                            Flow {
                                Layout.fillWidth: true
                                spacing: 14
                                Repeater {
                                    id: timeRep
                                    model: {
                                        var seen = [], c = backend.shiftCycle
                                        for (var i = 0; i < c.length; ++i)
                                            if (seen.indexOf(c[i]) < 0 && shOpt.kindOf(c[i]).work) seen.push(c[i])
                                        return seen
                                    }
                                    delegate: Row {
                                        required property string modelData
                                        spacing: 6
                                        Rectangle {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: 22; height: 22; radius: 11
                                            color: shOpt.kindOf(modelData).color
                                            Label { anchors.centerIn: parent; text: shOpt.kindOf(modelData).abbr.substring(0, 2); color: "#ffffff"; font.bold: true; font.pixelSize: 10 }
                                        }
                                        Label { anchors.verticalCenter: parent.verticalCenter; text: shOpt.kindOf(modelData).name; color: root.cFg }
                                        Field {
                                            id: tf
                                            width: 110
                                            text: backend.shiftTimes[modelData] || ""
                                            placeholderText: "07-19"
                                            onEditingFinished: bad = !backend.setShiftTime(modelData, text)
                                            property bool bad: false
                                            background: Rectangle { radius: 7; color: root.cAlt; border.color: tf.bad ? root.cDanger : root.cBorder }
                                        }
                                    }
                                }
                            }

                            // 4) kalendar: 4 nedelje od ovog ponedeljka
                            Label {
                                visible: backend.shiftCycle.length > 0
                                text: qsTr("Calendar — click a day for a swap, vacation, sick leave… (that day only)")
                                color: root.cFg; font.bold: true
                            }
                            GridLayout {
                                visible: backend.shiftCycle.length > 0
                                columns: 7
                                columnSpacing: 4
                                rowSpacing: 4
                                Repeater {
                                    model: [qsTr("Mon"), qsTr("Tue"), qsTr("Wed"), qsTr("Thu"), qsTr("Fri"), qsTr("Sat"), qsTr("Sun")]
                                    delegate: Label {
                                        required property string modelData
                                        Layout.preferredWidth: 58
                                        horizontalAlignment: Text.AlignHCenter
                                        text: modelData; color: root.cDim; font.pixelSize: 11
                                    }
                                }
                                Repeater {
                                    // zavisi od rasporeda, početka, vremena i izmena (poziv funkcije sam ne prati promene)
                                    model: { backend.shiftPattern; backend.shiftStart; backend.shiftOverrides; backend.shiftTimes
                                             backend.language; return backend.shiftCalendar(4) }
                                    delegate: Rectangle {
                                        required property var modelData
                                        objectName: "calendarDay"
                                        Layout.preferredWidth: 58
                                        Layout.preferredHeight: 50
                                        radius: 8
                                        opacity: modelData.past ? 0.45 : 1
                                        color: root.cBg
                                        border.color: modelData.today ? root.cAccent : root.cBorder
                                        border.width: modelData.today ? 2 : 1
                                        Label {
                                            x: 5; y: 3
                                            text: modelData.num + "."
                                            color: modelData.today ? root.cAccent : root.cDim
                                            font.pixelSize: 10; font.bold: modelData.today
                                        }
                                        Rectangle {
                                            anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 5 }
                                            width: 26; height: 26; radius: 13
                                            color: modelData.token ? modelData.color : "transparent"
                                            Label { anchors.centerIn: parent; text: modelData.abbr.substring(0, 2); color: "#ffffff"; font.bold: true; font.pixelSize: 11 }
                                            Rectangle {
                                                visible: modelData.override
                                                anchors { right: parent.right; top: parent.top; margins: -3 }
                                                width: 10; height: 10; radius: 5
                                                color: root.cAccent
                                                border.color: root.cBg; border.width: 1.5
                                            }
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: {
                                                kindMenu.mode = "day"; kindMenu.iso = modelData.iso; kindMenu.planned = modelData.planned
                                                kindMenu.popup()
                                            }
                                        }
                                        ToolTip.visible: calHov.hovered
                                        ToolTip.text: modelData.day + " " + modelData.num + "." + modelData.month + ". — " + modelData.name
                                                      + (modelData.time ? " " + modelData.time : "")
                                                      + (modelData.override ? qsTr(" (changed; scheduled: %1)").arg(modelData.plannedName) : "")
                                        HoverHandler { id: calHov }
                                    }
                                }
                            }

                            // 5) spisak izmena
                            Repeater {
                                model: backend.shiftOverrides
                                delegate: RowLayout {
                                    required property var modelData
                                    spacing: 8
                                    Rectangle { width: 10; height: 10; radius: 5; color: modelData.color }
                                    Label {
                                        text: qsTr("%1 %2.%3. — %4 (scheduled: %5)").arg(modelData.day).arg(modelData.num).arg(modelData.month)
                                              .arg(modelData.name).arg(modelData.plannedName)
                                        color: root.cFg
                                    }
                                    FlatButton {
                                        text: qsTr("Revert")
                                        implicitWidth: 70; implicitHeight: 28
                                        onClicked: backend.setShiftOverride(modelData.iso, "")
                                    }
                                }
                            }

                            // 6) napredno: tekst ciklusa i prvi dan
                            Label {
                                text: (advanced.visible ? "▾ " : "▸ ") + qsTr("Advanced (cycle as text, first day)")
                                color: root.cDim
                                font.pixelSize: 12
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: advanced.visible = !advanced.visible }
                            }
                            GridLayout {
                                id: advanced
                                visible: false
                                columns: 2
                                columnSpacing: 10
                                rowSpacing: 6
                                Label { text: qsTr("Cycle"); color: root.cFg }
                                Field {
                                    Layout.preferredWidth: 360
                                    // na jeziku korisnika (engleski "D, N, R, O"); u podešavanja idu interni kodovi
                                    placeholderText: qsTr("e.g. %1").arg(backend.shiftPatternExample)
                                    text: { backend.language; return backend.shiftPatternText }
                                    onEditingFinished: backend.shiftPatternText = text
                                }
                                Label { text: qsTr("First day of the cycle"); color: root.cFg }
                                RowLayout {
                                    Field {
                                        id: startField
                                        Layout.preferredWidth: 140
                                        placeholderText: qsTr("2026-11-28")
                                        text: backend.shiftStart
                                        onEditingFinished: backend.shiftStart = text
                                    }
                                    Label {
                                        visible: startField.text.trim() !== "" && !backend.shiftDateValid(startField.text)
                                        text: qsTr("✗ can't read this date")
                                        color: root.cDanger; font.pixelSize: 12
                                    }
                                }
                                Item { width: 1; height: 1 }
                                Hint {
                                    Layout.preferredWidth: 480
                                    text: qsTr("Codes: %1; anything else is shown as typed.").arg(shOpt.kinds.map(k => k.abbr + " " + k.name.toLowerCase()).join(", "))
                                }
                            }
                        }
                    }
                    Component {
                        id: teaOptions
                        ColumnLayout {
                            spacing: 6
                            Repeater {
                                model: backend.teaPresets
                                delegate: RowLayout {
                                    required property var modelData
                                    required property int index
                                    spacing: 8
                                    Field {
                                        Layout.preferredWidth: 180
                                        text: modelData.name
                                        onEditingFinished: backend.setTeaPreset(index, text, modelData.minutes)
                                    }
                                    SpinBox {
                                        from: 1; to: 240; editable: true
                                        value: modelData.minutes
                                        textFromValue: function (v) { return qsTr("%1 min").arg(v) }
                                        valueFromText: function (t) { return parseInt(t) || 3 }
                                        onValueModified: backend.setTeaPreset(index, modelData.name, value)
                                    }
                                    FlatButton { text: "×"; implicitWidth: 30; implicitHeight: 30; onClicked: backend.removeTeaPreset(index) }
                                }
                            }
                            FlatButton {
                                text: qsTr("+ Add tea")
                                implicitWidth: 130
                                enabled: backend.teaPresets.length < 6
                                onClicked: backend.addTeaPreset()
                            }
                            Hint { text: qsTr("The widget has a button for each kind (up to 6). The timer survives restarts; when it ends you get a notification and a sound.") }
                        }
                    }
                    Component {
                        id: quoteOptions
                        ColumnLayout {
                            spacing: 8
                            RowLayout {
                                spacing: 10
                                Label { text: qsTr("Title"); color: root.cFg; Layout.preferredWidth: 60 }
                                Field {
                                    Layout.preferredWidth: 220
                                    text: backend.quoteTitle
                                    placeholderText: qsTr("Quote of the day")
                                    onEditingFinished: backend.quoteTitle = text
                                }
                            }
                            RowLayout {
                                spacing: 10
                                Label { text: qsTr("Source"); color: root.cFg; Layout.preferredWidth: 60 }
                                FlatButton {
                                    text: qsTr("Built-in quotes")
                                    implicitWidth: 140
                                    highlighted: backend.quoteSource === "builtin"
                                    onClicked: backend.quoteSource = "builtin"
                                }
                                FlatButton {
                                    text: qsTr("My file")
                                    implicitWidth: 110
                                    highlighted: backend.quoteSource === "file"
                                    onClicked: backend.quoteSource = "file"
                                }
                            }
                            RowLayout {
                                visible: backend.quoteSource === "file"
                                spacing: 10
                                Label {
                                    id: qCount
                                    property int n: backend.quotesFileCount()
                                    text: n > 0 ? qsTr("%1 lines in the file").arg(n) : qsTr("the file is empty or missing (built-in quotes are used until then)")
                                    color: root.cDim
                                }
                                FlatButton {
                                    text: qsTr("Open file…")
                                    implicitWidth: 120
                                    onClicked: { backend.openQuotesFile(); qCount.n = backend.quotesFileCount() }
                                }
                            }
                            Hint {
                                text: backend.quoteSource === "file"
                                      ? qsTr("File: %1 — one line = one quote; the author (or the meaning, for a word of the day) goes after \" — \". That's also how you get a Word of the Day: change the title to \"Word of the day\".").arg(backend.quotesFilePath())
                                      : qsTr("About 55 proverbs and sayings of ancient authors; the same all day, the next one tomorrow.")
                            }
                        }
                    }
                    Component {
                        id: noteOptions
                        ColumnLayout {
                            spacing: 6
                            RowLayout {
                                spacing: 8
                                Label { text: qsTr("Color"); color: root.cFg; Layout.preferredWidth: 60 }
                                Repeater {
                                    model: [{ v: "yellow", c: "#fff3a6", t: qsTr("yellow") }, { v: "green", c: "#d3efcf", t: qsTr("green") },
                                            { v: "blue", c: "#d2e5f8", t: qsTr("blue") }, { v: "pink", c: "#f9d4e0", t: qsTr("pink") },
                                            { v: "theme", c: root.cAlt, t: qsTr("theme") }]
                                    delegate: Rectangle {
                                        required property var modelData
                                        readonly property bool sel: backend.noteColor === modelData.v
                                        width: 30; height: 30; radius: 15
                                        color: modelData.c
                                        border.color: sel ? root.cAccent : root.cBorder
                                        border.width: sel ? 3 : 1
                                        Label {
                                            anchors.centerIn: parent
                                            visible: modelData.v === "theme"
                                            text: "Aa"; color: root.cFg; font.pixelSize: 11
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: backend.noteColor = parent.modelData.v
                                            ToolTip.visible: containsMouse
                                            ToolTip.text: parent.modelData.t
                                        }
                                    }
                                }
                            }
                            Hint { text: qsTr("The text lives in ~/.local/share/wavewm/note.txt — you can also edit it in an editor and the widget follows. Esc finishes typing.") }
                        }
                    }
                    Component {
                        id: todoOptions
                        ColumnLayout {
                            spacing: 6
                            Check {
                                text: qsTr("Show completed tasks too (struck through, below open ones)")
                                checked: backend.todoShowDone
                                onToggled: backend.todoShowDone = checked
                            }
                            Hint { text: qsTr("Tasks live in ~/.local/share/wavewm/todo.json. On the widget: Enter adds, the circle completes, double-click edits, × deletes, \"Clear completed\" removes done ones.") }
                        }
                    }
                    Component {
                        id: countdownOptions
                        GridLayout {
                            columns: 2
                            columnSpacing: 10
                            rowSpacing: 6
                            Label { text: qsTr("Name"); color: root.cFg }
                            Field {
                                Layout.preferredWidth: 300
                                placeholderText: qsTr("e.g. New Year")
                                text: backend.countdownLabel
                                onEditingFinished: backend.countdownLabel = text
                            }
                            Label { text: qsTr("Date and time"); color: root.cFg }
                            Field {
                                id: countField
                                Layout.preferredWidth: 300
                                placeholderText: qsTr("2026-12-31 23:59 or 31.12.2026. 23:59")
                                text: backend.countdownTo
                                onEditingFinished: backend.countdownTo = text
                            }
                            Item { width: 1; height: 1 }
                            Label {
                                readonly property string parsed: backend.countdownPreview(countField.text)
                                text: countField.text.trim() === "" ? qsTr("Without a time = midnight of that day.")
                                      : parsed !== "" ? "✓ " + parsed : qsTr("✗ can't read this date")
                                color: countField.text.trim() !== "" && parsed === "" ? root.cDanger : root.cDim
                                font.pixelSize: 12
                            }
                        }
                    }
                }

                // ===== Ikonice =====
                Page {
                    Heading { text: qsTr("Desktop icons") }
                    Hint { text: qsTr("Shows applications and files from the Desktop folder. Icons are drawn by wavewm-desktop, which the WM starts when you turn this on.") }
                    RowLayout {
                        Label { text: qsTr("Icon theme"); color: root.cFg; Layout.preferredWidth: 90 }
                        ComboBox {
                            Layout.preferredWidth: 300
                            // indeks iz niza (ne find()): find() se izvrši prije punjenja modela i ostane 0
                            model: [qsTr("(system)")].concat(root.withCurrent(backend.iconThemes, backend.iconTheme))
                            currentIndex: backend.iconTheme === "" ? 0 : 1 + root.withCurrent(backend.iconThemes, backend.iconTheme).indexOf(backend.iconTheme)
                            onActivated: backend.iconTheme = currentIndex === 0 ? "" : currentText
                        }
                    }
                    Hint { text: qsTr("Used for desktop icons and GTK applications (e.g. Papirus). Running applications pick it up after a restart.") }
                    Check {
                        text: qsTr("Show icons")
                        checked: backend.desktopIcons
                        onToggled: backend.desktopIcons = checked
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        enabled: backend.desktopIcons
                        opacity: enabled ? 1 : 0.45
                        spacing: 14
                        RowLayout {
                            spacing: 14
                            Repeater {
                                model: [
                                    { mode: "grid", title: qsTr("Aligned and locked"), text: qsTr("A grid, row by row. Icons can't be moved.") },
                                    { mode: "free", title: qsTr("Free"), text: qsTr("Drag an icon wherever you like; the spot is remembered.") }
                                ]
                                delegate: Card {
                                    id: modeCard
                                    required property var modelData
                                    readonly property bool sel: backend.desktopMode === modelData.mode
                                    Layout.preferredWidth: 270
                                    Layout.preferredHeight: 150
                                    border.color: sel ? root.cAccent : root.cBorder
                                    border.width: sel ? 2 : 1
                                    Item {
                                        x: 14; y: 14; width: 242; height: 66
                                        // sličica rasporeda
                                        Repeater {
                                            model: 8
                                            delegate: Rectangle {
                                                required property int index
                                                readonly property bool grid: modeCard.modelData.mode === "grid"
                                                readonly property var free: [[10, 6], [70, 30], [34, 38], [150, 10], [190, 36], [118, 40], [214, 8], [96, 4]]
                                                width: 22; height: 22; radius: 5
                                                x: grid ? 8 + Math.floor(index / 2) * 56 : free[index][0]
                                                y: grid ? 4 + (index % 2) * 30 : free[index][1]
                                                color: modeCard.sel ? root.cAccent : root.cDim
                                                opacity: 0.8
                                            }
                                        }
                                    }
                                    Column {
                                        x: 14; y: 88; width: parent.width - 28; spacing: 2
                                        Label { text: modeCard.modelData.title; color: root.cFg; font.bold: true }
                                        Label { text: modeCard.modelData.text; color: root.cDim; font.pixelSize: 12; width: parent.width; wrapMode: Text.WordWrap }
                                    }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: backend.desktopMode = modeCard.modelData.mode }
                                }
                            }
                        }
                        RowLayout {
                            Label { text: qsTr("Icon size"); color: root.cFg; Layout.preferredWidth: 140 }
                            SpinBox {
                                from: 32; to: 128; stepSize: 8
                                value: backend.desktopSize
                                onValueModified: backend.desktopSize = value
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Label { text: qsTr("Folder"); color: root.cFg; Layout.preferredWidth: 140 }
                            Field {
                                Layout.fillWidth: true
                                text: backend.desktopFolder
                                placeholderText: qsTr("~/Desktop (default)")
                                onTextEdited: backend.desktopFolder = text
                            }
                            FlatButton { text: qsTr("Choose…"); onClicked: picker.pick("folder", qsTr("Choose the icons folder"), backend.desktopFolder, p => backend.desktopFolder = p) }
                            FlatButton { text: qsTr("Default"); implicitWidth: 140; onClicked: backend.desktopFolder = "" }
                        }
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Radni prostori =====
                Page {
                    Heading { text: qsTr("Workspaces") }
                    Hint { text: qsTr("The count and names apply right after \"Apply\". Windows on removed workspaces move to the last remaining one. Super+1…9 switch workspaces.") }
                    RowLayout {
                        Label { text: qsTr("Number of workspaces"); color: root.cFg; Layout.preferredWidth: 190 }
                        SpinBox {
                            from: 1; to: 10
                            value: backend.workspaceCount
                            onValueModified: backend.workspaceCount = value
                        }
                    }
                    Repeater {
                        model: backend.workspaceCount
                        delegate: RowLayout {
                            required property int index
                            Layout.fillWidth: true
                            Label { text: qsTr("Workspace %1").arg(index + 1); color: root.cFg; Layout.preferredWidth: 190 }
                            Field {
                                Layout.preferredWidth: 260
                                text: backend.workspaceNames[index] || ""
                                onEditingFinished: backend.setWorkspaceName(index, text)
                            }
                        }
                    }
                    Item { Layout.fillHeight: true }
                }

                // ===== Qt i GTK =====
                Page {
                    Heading { text: qsTr("Qt and GTK applications") }
                    Check {
                        text: qsTr("The WM publishes the font, DPI, cursor and icons to GTK applications live (XSETTINGS)")
                        checked: backend.xsettings
                        onToggled: backend.xsettings = checked
                    }
                    Hint { text: qsTr("Turn off if you already run xsettingsd or gnome-settings-daemon. With XSETTINGS, GTK applications follow changes right away, without a restart.") }
                    RowLayout {
                        Label { text: qsTr("Qt application theme"); color: root.cFg; Layout.preferredWidth: 190 }
                        ComboBox {
                            Layout.preferredWidth: 280
                            textRole: "t"; valueRole: "v"
                            model: root.qtThemeOpts
                            currentIndex: root.optIndex(root.qtThemeOpts, backend.qtPlatformTheme)
                            onActivated: backend.qtPlatformTheme = currentValue
                        }
                    }
                    Hint { text: qsTr("Applies to programs started after \"Apply\" (the WM passes them QT_QPA_PLATFORMTHEME). Needs the qt6ct package (and kvantum for Kvantum). The font and icons from these settings are also written to qt6ct.conf; Qt colors and style are chosen in qt6ct or Kvantum Manager.") }
                    Item { Layout.fillHeight: true }
                }

                // ===== Jezik =====
                Page {
                    id: langPage
                    Heading { text: qsTr("Language") }
                    // nazivi jezika su uvek na svom jeziku (da se nađu i kad je trenutni jezik nepoznat), a ispod
                    // je naziv na trenutnom jeziku; spisak dolazi iz po/LINGUAS
                    readonly property var langs: [
                        { v: "auto", t: qsTr("Automatic"), d: qsTr("Follow the system language (set by the installer or LANG). Currently: %1")
                              .arg(langPage.nameOf(backend.systemLanguage)) }
                    ].concat(backend.languages.map(l => ({ v: l.v, t: l.t, d: l.e ? qsTranslate("wavewm", l.e) : l.v })))
                    function nameOf(code) {
                        const l = backend.languages.find(x => x.v === code)
                        return l ? l.t : code
                    }
                    Hint { text: qsTr("Language of WaveWM: settings, desktop, menus, launcher, lock screen and notifications. The settings window switches right away; the rest after \"Apply\".") }
                    Card {
                        Layout.fillWidth: true
                        Layout.topMargin: 6
                        implicitHeight: langCol.implicitHeight + 12
                        // „Automatski“ preko cele širine (duži opis), jezici u dve kolone
                        Flow {
                            id: langCol
                            x: 6; y: 6
                            width: parent.width - 12
                            readonly property int columns: width > 640 ? 2 : 1
                            Repeater {
                                model: langPage.langs
                                delegate: Rectangle {
                                    id: langRow
                                    required property var modelData
                                    required property int index
                                    objectName: "langOption"
                                    readonly property bool current: backend.language === modelData.v
                                    width: index === 0 ? langCol.width : Math.floor(langCol.width / langCol.columns)
                                    height: 54
                                    radius: 8
                                    color: langMouse.containsMouse ? Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.10) : "transparent"
                                    Rectangle {
                                        id: dot
                                        x: 14; anchors.verticalCenter: parent.verticalCenter
                                        width: 20; height: 20; radius: 10
                                        color: "transparent"
                                        border.width: 2
                                        border.color: langRow.current ? root.cAccent : root.cBorder
                                        Rectangle {
                                            anchors.centerIn: parent
                                            width: 10; height: 10; radius: 5
                                            color: root.cAccent
                                            visible: langRow.current
                                        }
                                    }
                                    Column {
                                        anchors.left: dot.right; anchors.leftMargin: 14
                                        anchors.right: parent.right; anchors.rightMargin: 14
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 2
                                        Label { text: langRow.modelData.t; color: root.cFg; font.pixelSize: 14; font.bold: langRow.current }
                                        Label {
                                            width: parent.width
                                            text: langRow.modelData.d
                                            color: root.cDim; font.pixelSize: 12
                                            elide: Text.ElideRight
                                        }
                                    }
                                    MouseArea {
                                        id: langMouse
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: backend.language = langRow.modelData.v
                                    }
                                }
                            }
                        }
                    }
                    Section { text: qsTr("For distributions and installers") }
                    Hint {
                        textFormat: Text.RichText
                        text: qsTr("With <b>Automatic</b>, WaveWM uses the language from <tt>/etc/xdg/wavewm/appearance.toml</tt> (<tt>language = \"sr@latin\"</tt>) if present, otherwise the system locale (<tt>LANG</tt>, set by installers such as Calamares). Available codes: %1.").arg(backend.languages.map(l => l.v).join(", "))
                    }
                    Item { Layout.fillHeight: true }
                }
            }

            // ── donja traka ──────────────────────────────────────────
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 62
                color: root.cAlt
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 24
                    anchors.rightMargin: 24
                    spacing: 10
                    Label {
                        Layout.fillWidth: true
                        text: backend.status
                        color: root.cDim
                        elide: Text.ElideRight
                    }
                    FlatButton { text: qsTr("Revert"); enabled: backend.dirty; onClicked: backend.revert() }
                    PrimaryButton { text: qsTr("Apply"); onClicked: backend.apply() }
                }
            }
        }
    }

    // ===== Birač foldera / slike =====
    // Umesto Qt-ovog dijaloga (bez platformske teme dobija se Basic stil u boji akcenta): u bojama teme, kao ostatak
    // postavki. picker.pick("folder" | "image", naslov, početni folder, funkcija(putanja))
    Popup {
        id: picker
        objectName: "pathPicker"
        property string mode: "folder"
        property string title: ""
        property string dir: ""
        property string selected: ""
        property var done: null
        readonly property var entries: { dir; return visible ? backend.listDirectory(dir, mode === "image") : [] }
        readonly property string target: selected !== "" ? selected : (mode === "folder" ? dir : "")
        property int targetCount: -1
        function pick(m, t, start, cb) {
            mode = m; title = t; done = cb; selected = ""
            const s = start && start !== "" ? (backend.isDirectory(start) ? start : backend.parentDirectory(start)) : ""
            dir = s !== "" && backend.isDirectory(s) ? s : backend.places()[0].path
            open()
        }
        function go(d) { dir = d; selected = ""; list.positionViewAtBeginning() }
        function accept() {
            if (target === "" || (mode === "image" && backend.isDirectory(target))) return
            const cb = done; const t = target
            close()
            if (cb) cb(t)
        }
        onTargetChanged: { targetCount = -1; countTimer.restart() }
        Timer { id: countTimer; interval: 250; onTriggered: picker.targetCount = picker.mode === "folder" && picker.target !== "/" ? backend.imageCount(picker.target) : -1 }

        modal: true
        focus: true
        anchors.centerIn: Overlay.overlay
        width: Math.min(820, root.width - 60)
        height: Math.min(580, root.height - 60)
        padding: 0
        Overlay.modal: Rectangle { color: "#66000000" }
        background: Rectangle { color: root.cBg; radius: 12; border.color: root.cBorder }

        contentItem: ColumnLayout {
            spacing: 0
            Keys.onPressed: e => {
                if (e.key === Qt.Key_Backspace) { picker.go(backend.parentDirectory(picker.dir)); e.accepted = true }
                else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { picker.accept(); e.accepted = true }
            }
            // naslov
            RowLayout {
                Layout.fillWidth: true
                Layout.margins: 16
                Layout.bottomMargin: 10
                Label { text: picker.title; color: root.cFg; font.pixelSize: 17; font.bold: true; Layout.fillWidth: true; elide: Text.ElideRight }
                FlatButton { text: "✕"; implicitWidth: 34; implicitHeight: 34; onClicked: picker.close() }
            }
            // putanja: nazad + delovi putanje (klik = idi tamo)
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 16; Layout.rightMargin: 16
                spacing: 8
                FlatButton {
                    text: "↑"; implicitWidth: 36; implicitHeight: 34
                    enabled: picker.dir !== "/"
                    ToolTip.visible: hovered; ToolTip.text: qsTr("Up one folder (Backspace)")
                    onClicked: picker.go(backend.parentDirectory(picker.dir))
                }
                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: 34
                    radius: 7
                    color: root.cAlt
                    border.color: root.cBorder
                    ListView {
                        id: crumbs
                        anchors { fill: parent; leftMargin: 6; rightMargin: 6 }
                        orientation: ListView.Horizontal
                        clip: true
                        interactive: contentWidth > width
                        model: { const p = picker.dir.split("/").filter(x => x !== ""); return [""].concat(p) }
                        onCountChanged: positionViewAtEnd()
                        delegate: Row {
                            required property string modelData
                            required property int index
                            height: crumbs.height
                            Label { visible: index > 1; text: "›"; color: root.cDim; anchors.verticalCenter: parent.verticalCenter; rightPadding: 2 }
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: crumbLbl.implicitWidth + 14; height: 26; radius: 5
                                color: crumbMa.containsMouse ? root.cBg : "transparent"
                                Label {
                                    id: crumbLbl
                                    anchors.centerIn: parent
                                    text: index === 0 ? "/" : modelData
                                    color: index === crumbs.count - 1 ? root.cFg : root.cDim
                                    font.bold: index === crumbs.count - 1
                                }
                                MouseArea {
                                    id: crumbMa
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: picker.go("/" + picker.dir.split("/").filter(x => x !== "").slice(0, index).join("/"))
                                }
                            }
                        }
                    }
                }
            }
            // mesta + sadržaj foldera
            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.margins: 16
                Layout.topMargin: 12
                spacing: 12
                ColumnLayout {
                    Layout.preferredWidth: 170
                    Layout.minimumWidth: 170
                    Layout.maximumWidth: 170
                    Layout.fillWidth: false
                    Layout.fillHeight: true
                    spacing: 2
                    Label { text: qsTr("Places"); color: root.cDim; font.pixelSize: 12; font.bold: true; Layout.leftMargin: 10; Layout.bottomMargin: 4 }
                    Repeater {
                        model: picker.visible ? backend.places() : []
                        Rectangle {
                            required property var modelData
                            readonly property bool here: picker.dir === modelData.path
                            Layout.fillWidth: true
                            implicitHeight: 34
                            radius: 7
                            color: here ? Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.16) : (placeMa.containsMouse ? root.cAlt : "transparent")
                            Label {
                                anchors { verticalCenter: parent.verticalCenter; left: parent.left; leftMargin: 10; right: parent.right; rightMargin: 6 }
                                text: modelData.label
                                color: here ? root.cAccent : root.cFg
                                font.bold: here
                                elide: Text.ElideRight
                            }
                            MouseArea { id: placeMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: picker.go(modelData.path) }
                        }
                    }
                    Item { Layout.fillHeight: true }
                }
                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    radius: 9
                    color: root.cAlt
                    border.color: root.cBorder
                    ListView {
                        id: list
                        anchors { fill: parent; margins: 4 }
                        clip: true
                        model: picker.entries
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar { }
                        delegate: Rectangle {
                            id: row
                            required property var modelData
                            readonly property bool isSel: picker.selected === modelData.path
                            width: list.width - 10
                            height: picker.mode === "image" && !modelData.dir ? 56 : 38
                            radius: 7
                            color: isSel ? Qt.rgba(root.cAccent.r, root.cAccent.g, root.cAccent.b, 0.18)
                                         : (rowMa.containsMouse ? Qt.rgba(root.cFg.r, root.cFg.g, root.cFg.b, 0.06) : "transparent")
                            RowLayout {
                                anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
                                spacing: 10
                                Item {          // ikonica foldera, crtana (bez emoji fonta i teme ikona)
                                    visible: row.modelData.dir
                                    implicitWidth: 20; implicitHeight: 15
                                    Rectangle { x: 0; y: 0; width: 9; height: 5; radius: 1.5; color: root.cAccent; opacity: 0.85 }
                                    Rectangle { x: 0; y: 2; width: 20; height: 13; radius: 2.5; color: root.cAccent }
                                }
                                Image {
                                    visible: !row.modelData.dir
                                    Layout.preferredWidth: 72; Layout.preferredHeight: 44
                                    source: row.modelData.dir ? "" : "file://" + row.modelData.path
                                    sourceSize: Qt.size(144, 88)
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                    clip: true
                                }
                                Label {
                                    Layout.fillWidth: true
                                    text: row.modelData.name
                                    color: row.isSel ? root.cAccent : root.cFg
                                    font.bold: row.isSel
                                    elide: Text.ElideMiddle
                                }
                                Label { visible: row.modelData.dir; text: "›"; color: root.cDim; font.pixelSize: 16 }
                            }
                            MouseArea {
                                id: rowMa
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    if (row.modelData.dir && picker.mode === "image") picker.go(row.modelData.path)
                                    else picker.selected = row.modelData.path
                                }
                                onDoubleClicked: row.modelData.dir ? picker.go(row.modelData.path) : picker.accept()
                            }
                        }
                        Label {
                            anchors.centerIn: parent
                            visible: list.count === 0
                            text: picker.mode === "image" ? qsTr("No folders or images here") : qsTr("No subfolders here")
                            color: root.cDim
                        }
                    }
                }
            }
            // dno: šta će biti izabrano + dugmad
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: 64
                color: root.cAlt
                radius: 12
                Rectangle { anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; height: 12; color: root.cAlt }   // gornji uglovi ravni
                Rectangle { anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top; height: 1; color: root.cBorder }
                RowLayout {
                    anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
                    spacing: 10
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        Label {
                            Layout.fillWidth: true
                            text: picker.target === "" ? (picker.mode === "image" ? qsTr("Click an image") : "") : picker.target.split("/").pop() || "/"
                            color: root.cFg; font.bold: true; elide: Text.ElideMiddle
                        }
                        Label {
                            Layout.fillWidth: true
                            visible: picker.mode === "folder"
                            text: picker.targetCount < 0 ? picker.target
                                  : picker.targetCount === 0 ? qsTr("No images here yet")
                                  : qsTr("%n image(s), subfolders included", "", picker.targetCount)
                            color: picker.targetCount === 0 ? root.cDanger : root.cDim
                            font.pixelSize: 12; elide: Text.ElideMiddle
                        }
                    }
                    FlatButton { text: qsTr("Cancel"); implicitWidth: 110; onClicked: picker.close() }
                    PrimaryButton {
                        text: picker.mode === "image" ? qsTr("Use image") : qsTr("Choose folder")
                        implicitWidth: 150
                        enabled: picker.target !== "" && !(picker.mode === "image" && backend.isDirectory(picker.target))
                        onClicked: picker.accept()
                    }
                }
            }
        }
    }

    Popup {
        id: unsavedDialog
        modal: true
        anchors.centerIn: Overlay.overlay
        width: 440
        padding: 22
        background: Rectangle { color: root.cAlt; radius: 10; border.color: root.cBorder }
        contentItem: ColumnLayout {
            spacing: 14
            Label { text: qsTr("Unapplied changes"); color: root.cFg; font.bold: true; font.pixelSize: 16 }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: root.cDim
                text: qsTr("You changed settings but didn't click \"Apply\". Save them before closing?")
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 8
                FlatButton { text: qsTr("Cancel"); implicitWidth: 90; onClicked: unsavedDialog.close() }
                FlatButton { text: qsTr("Discard"); implicitWidth: 90; onClicked: { root.forceClose = true; unsavedDialog.close(); root.close() } }
                PrimaryButton {
                    text: qsTr("Apply and close"); implicitWidth: 170
                    onClicked: { if (backend.apply()) { root.forceClose = true; unsavedDialog.close(); root.close() } }
                }
            }
        }
    }

}
