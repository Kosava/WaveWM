import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

// Jedan prozor po ekranu: pozadina na svakom, ikonice samo na primarnom.
// Izbor: klik = jedna ikonica, Ctrl+klik = dodaj/ukloni, klik na prazno = ništa.
// Tastatura (kad je kliknuta radna površina): F2 preimenuj, Delete u smeće, Enter otvori,
// Ctrl+A sve, Esc poništi izbor.
Item {
    id: rootItem

    Instantiator {
        model: backend.screens
        delegate: Window {
            id: win
            required property var modelData
            readonly property bool primary: modelData.primary
            readonly property var scr: {
                var list = Qt.application.screens
                for (var i = 0; i < list.length; ++i) if (list[i].name === modelData.name) return list[i]
                return null
            }
            // ikonica čije se ime upravo mijenja (F2) i poruka ako preimenovanje nije uspjelo
            property string renamingId: ""
            property string renameError: ""

            screen: scr
            x: modelData.x
            y: modelData.y
            width: modelData.w
            height: modelData.h
            color: "#1a1b26"
            flags: Qt.Window | Qt.FramelessWindowHint
            title: "wavewm-desktop"

            // Pozadina se prikazuje tek kad je učitana (dve slike naizmenično: nova se učitava dok stara stoji),
            // a dok je nema, prozor ne pokriva ekran — inače bi se na trenutak videla boja prozora („treptaj“).
            property bool backdropShown: false
            property int frontImage: 0
            readonly property string backdropSource: backend.hasWallpaper
                    ? "image://rootbg/%1,%2,%3,%4/%5".arg(win.x).arg(win.y).arg(win.width).arg(win.height).arg(backend.wallpaperSerial)
                    : ""
            function loadBackdrop() {
                if (backdropSource === "") {
                    bg0.source = ""; bg1.source = ""
                    backdropShown = false
                    return
                }
                var back = frontImage === 0 ? bg1 : bg0
                if (back.source.toString() !== backdropSource) back.source = backdropSource
            }
            function backdropLoaded(index) {
                if (index === frontImage && backdropShown) return
                frontImage = index
                backdropShown = true
                ;(index === 0 ? bg1 : bg0).source = ""          // stara slika više ne treba
                refreshMask()
                updateVisible()
            }
            function updateVisible() {
                visible = backdropShown || (primary && !backend.hasWallpaper && !backend.waitingForWallpaper)
            }
            onBackdropSourceChanged: loadBackdrop()

            function refreshMask() { backend.updateMask(win, primary, backdropShown) }

            // Tastatura stiže tek kad WM da fokus (klik na radnu površinu traži ga preko _NET_ACTIVE_WINDOW).
            function takeKeyboard() {
                win.requestActivate()
                keys.forceActiveFocus()
            }
            function startRename(id) {
                if (!win.primary || id === "") return
                win.renameError = ""
                win.renamingId = id
                win.requestActivate()          // fokus unutar prozora preuzima polje za ime
            }
            function commitRename(id, text) {
                if (win.renamingId !== id) return
                var err = backend.rename(id, text)
                if (err === "") {
                    backend.setEditRect(0, 0, 0, 0)
                    win.renamingId = ""
                    win.renameError = ""
                    keys.forceActiveFocus()
                } else {
                    win.renameError = err
                }
            }
            function cancelRename() {
                backend.setEditRect(0, 0, 0, 0)
                win.renamingId = ""
                win.renameError = ""
                keys.forceActiveFocus()
            }

            Component.onCompleted: {
                // bez pozadine prikazuje se samo prozor s ikonicama (primarni ekran)
                backend.prepareWindow(win)
                refreshMask()
                loadBackdrop()
                updateVisible()
            }
            Connections {
                target: backend
                function onItemsChanged() { win.refreshMask() }
                function onConfigChanged() { win.refreshMask(); win.updateVisible() }
                function onWallpaperChanged() { win.loadBackdrop(); win.refreshMask(); win.updateVisible() }
                function onDraggingChanged() { win.refreshMask() }
                function onWidgetRectsChanged() { win.refreshMask() }
                function onRenameRequested(id) { win.startRename(id) }
            }

            // pozadina koju je WM postavio na root, tačno deo ovog ekrana (bg0/bg1 naizmenično, v. loadBackdrop)
            Image {
                id: bg0
                anchors.fill: parent
                visible: win.backdropShown && win.frontImage === 0
                asynchronous: true
                cache: false
                fillMode: Image.Stretch
                onStatusChanged: if (status === Image.Ready && source.toString() !== "") win.backdropLoaded(0)
            }
            Image {
                id: bg1
                anchors.fill: parent
                visible: win.backdropShown && win.frontImage === 1
                asynchronous: true
                cache: false
                fillMode: Image.Stretch
                onStatusChanged: if (status === Image.Ready && source.toString() !== "") win.backdropLoaded(1)
            }

            // tastatura radne površine
            Item {
                id: keys
                focus: true
                Keys.onPressed: (event) => {
                    if (win.renamingId !== "") return
                    var sel = backend.selection
                    if (event.key === Qt.Key_F2 && sel.length > 0) {
                        win.startRename(sel[sel.length - 1])
                    } else if (event.key === Qt.Key_Delete && sel.length > 0) {
                        backend.trashSelection()
                    } else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && sel.length > 0) {
                        backend.activateSelection()
                    } else if (event.key === Qt.Key_A && (event.modifiers & Qt.ControlModifier)) {
                        backend.selectAll()
                    } else if (event.key === Qt.Key_Escape) {
                        backend.clearSelection()
                    } else {
                        return
                    }
                    event.accepted = true
                }
            }

            // desni klik na pozadinu (kad pozadinu crta ova aplikacija, klik ne stiže do WM-a);
            // lijevi klik na prazno poništava izbor
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                onPressed: (mouse) => {
                    if (win.renamingId !== "") win.cancelRename()
                    if (mouse.button === Qt.RightButton) {
                        backend.openMenu()
                    } else {
                        backend.closeMenu()
                        if (!(mouse.modifiers & Qt.ControlModifier)) backend.clearSelection()
                        win.takeKeyboard()
                    }
                }
            }

            // radna površina bez prostora koji zauzima panel
            Item {
                id: area
                visible: win.primary
                x: modelData.ax
                y: modelData.ay
                width: modelData.aw
                height: modelData.ah

                Repeater {
                    model: backend.items
                    delegate: Item {
                        id: cell
                        required property var modelData
                        readonly property bool selected: backend.selection.indexOf(modelData.id) >= 0
                        readonly property bool renaming: win.renamingId === modelData.id
                        x: modelData.x
                        y: modelData.y
                        width: backend.cellWidth
                        height: backend.cellHeight
                        z: renaming ? 10 : 0

                        Rectangle {
                            anchors.fill: parent
                            radius: 8
                            // bez pozadine prozor je maskiran na ćelije, pa im treba puna boja
                            color: cell.selected ? "#5e7ad6" : (backend.hasWallpaper ? (hover.containsMouse ? "#40ffffff" : "transparent") : (hover.containsMouse ? "#33375a" : "#24253a"))
                            opacity: cell.selected && backend.hasWallpaper ? 0.55 : 1
                        }
                        Image {
                            id: ico
                            anchors.horizontalCenter: parent.horizontalCenter
                            y: 6
                            width: backend.iconSize
                            height: backend.iconSize
                            sourceSize: Qt.size(backend.iconSize, backend.iconSize)
                            source: "image://icons/" + encodeURIComponent(cell.modelData.icon)
                            smooth: true
                        }
                        Text {
                            anchors.top: ico.bottom
                            anchors.topMargin: 4
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: parent.width - 8
                            visible: !cell.renaming
                            text: cell.modelData.name
                            color: "white"
                            style: Text.Outline
                            styleColor: "#cc000000"
                            font.pixelSize: 12
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                        }
                        MouseArea {
                            id: hover
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            drag.target: backend.locked || cell.renaming ? null : cell
                            drag.threshold: 3
                            drag.minimumX: 0
                            drag.minimumY: 0
                            drag.maximumX: area.width - cell.width
                            drag.maximumY: area.height - cell.height
                            onPressed: (mouse) => {
                                if (win.renamingId !== "" && !cell.renaming) win.cancelRename()
                                var ctrl = (mouse.modifiers & Qt.ControlModifier) !== 0
                                if (mouse.button === Qt.RightButton) {
                                    // desni klik van izbora bira samo tu ikonicu; unutar izbora meni važi za sve
                                    if (!cell.selected) backend.select(cell.modelData.id, false)
                                    backend.openItemMenu(cell.modelData.id)
                                } else {
                                    backend.closeMenu()
                                    if (ctrl) backend.select(cell.modelData.id, true)
                                    else if (!cell.selected) backend.select(cell.modelData.id, false)
                                }
                                win.takeKeyboard()
                            }
                            onReleased: (mouse) => {
                                // običan klik (bez vučenja) na jednu od više izabranih: ostaje samo ona
                                var ctrl = (mouse.modifiers & Qt.ControlModifier) !== 0
                                if (mouse.button === Qt.LeftButton && !ctrl && !drag.active && backend.selection.length > 1)
                                    backend.select(cell.modelData.id, false)
                            }
                            onDoubleClicked: (mouse) => {
                                if (!(mouse.modifiers & Qt.ControlModifier)) backend.activate(cell.modelData.id)
                            }
                            drag.onActiveChanged: {
                                backend.dragging = drag.active
                                if (!drag.active) backend.moveItem(cell.modelData.id, cell.x, cell.y)
                            }
                            cursorShape: Qt.ArrowCursor
                        }

                        // polje za novo ime (F2 ili „Preimenuj…“ iz menija)
                        Loader {
                            id: editor
                            active: cell.renaming
                            // bez pozadine prozor je maskiran na ćelije: polje (šire od ćelije) se dodaje u masku
                            function publishRect() {
                                if (!active || !item) return
                                backend.setEditRect(cell.x + x, cell.y + y, width, item.height)
                            }
                            onLoaded: publishRect()
                            onHeightChanged: publishRect()
                            onXChanged: publishRect()
                            anchors.top: ico.bottom
                            anchors.topMargin: 2
                            width: Math.max(parent.width + 40, 160)
                            // centrirano ispod ikonice, ali nikad van radne površine (ikonice uz lijevu ivicu)
                            x: Math.max(-cell.x, Math.min((cell.width - width) / 2, area.width - cell.x - width))
                            sourceComponent: Column {
                                spacing: 2
                                onHeightChanged: editor.publishRect()
                                TextField {
                                    id: field
                                    width: parent.width
                                    font.pixelSize: 12
                                    color: "white"
                                    selectionColor: "#5e7ad6"
                                    background: Rectangle { color: "#1f2335"; border.color: win.renameError === "" ? "#7aa2f7" : "#f7768e"; radius: 4 }
                                    Component.onCompleted: {
                                        text = backend.editableName(cell.modelData.id)
                                        // ime bez ekstenzije je označeno, kao u menadžerima fajlova
                                        var dot = text.lastIndexOf(".")
                                        if (dot > 0 && !cell.modelData.dir && !cell.modelData.id.endsWith(".desktop")) select(0, dot)
                                        else selectAll()
                                        forceActiveFocus()
                                    }
                                    Keys.onReturnPressed: Qt.callLater(win.commitRename, cell.modelData.id, text)
                                    Keys.onEnterPressed: Qt.callLater(win.commitRename, cell.modelData.id, text)
                                    Keys.onEscapePressed: win.cancelRename()
                                    onTextEdited: win.renameError = ""
                                }
                                Rectangle {
                                    visible: win.renameError !== ""
                                    width: parent.width
                                    height: errText.implicitHeight + 8
                                    radius: 4
                                    color: "#f7768e"
                                    Text {
                                        id: errText
                                        anchors.centerIn: parent
                                        width: parent.width - 8
                                        text: win.renameError
                                        color: "#1a1b26"
                                        font.pixelSize: 11
                                        wrapMode: Text.Wrap
                                        horizontalAlignment: Text.AlignHCenter
                                    }
                                }
                            }
                        }
                    }
                }

                // ── widgeti (Postavke → Widgeti) ──
                // Kolona: widgeti jedan ispod drugog od izabranog ugla; kad ne staju, nastavljaju u sledećoj koloni
                // (nikad ispod panela). Slobodno: svaki se prevlači za ručicu ⠿ i pamti položaj (widget-positions.json).
                Item {
                    id: widgets
                    readonly property bool atRight: backend.widgetCorner.indexOf("right") >= 0
                    readonly property bool atBottom: backend.widgetCorner.indexOf("bottom") >= 0
                    readonly property bool free: backend.widgetLayout === "free"
                    readonly property var c: backend.colors
                    readonly property int margin: 18
                    readonly property int gap: 12
                    property string dragging: ""          // ime widgeta koji se upravo vuče
                    visible: backend.clockWidget || backend.weatherWidget || backend.systemWidget
                             || backend.pomodoroWidget || backend.countdownWidget || backend.noteWidget || backend.todoWidget
                             || backend.worldWidget || backend.shiftsWidget || backend.teaWidget || backend.quoteWidget
                    x: 0; y: 0
                    width: area.width
                    height: area.height
                    z: 5

                    // boja teme sa providnošću (radi i na Qt 6.4)
                    function al(hex, a) { var col = Qt.lighter(hex, 1.0); return Qt.rgba(col.r, col.g, col.b, a) }
                    function cards() {
                        return { clock: clockCard, weather: weatherCard, system: sysCard, pomodoro: pomoCard, countdown: countCard,
                                 note: noteCard, todo: todoCard, world: worldCard, shifts: shiftCard, tea: teaCard, quote: quoteCard }
                    }
                    function publish() {
                        var list = []
                        if (visible) {
                            for (var i = 0; i < children.length; ++i) {
                                var ch = children[i]
                                if (ch.visible && ch.width > 0 && ch.height > 0)
                                    list.push({ x: Math.round(x + ch.x), y: Math.round(y + ch.y), w: Math.round(ch.width), h: Math.round(ch.height) })
                            }
                        }
                        backend.setWidgetRects(list)
                    }
                    function clamp(v, lo, hi) { return Math.max(lo, Math.min(hi, v)) }
                    function relayout() {
                        var map = cards(), order = backend.widgetOrder, pos = backend.widgetPositions
                        var W = width, H = height, m = margin, colW = 300
                        var col = 0, used = 0
                        for (var i = 0; i < order.length; ++i) {
                            var name = order[i], card = map[name]
                            if (!card || !card.visible) continue
                            var h = card.height
                            var p = free ? pos[name] : undefined
                            if (p) {
                                // prevučen widget stoji gde ga je korisnik ostavio; ostali zatvaraju rupu
                                if (name !== dragging) {
                                    card.x = clamp(p.x, 0, Math.max(0, W - card.width))
                                    card.y = clamp(p.y, 0, Math.max(0, H - h))
                                }
                                continue
                            }
                            // kolona: sledeća kolona kad kartica ne staje (prva u koloni uvek ostaje)
                            if (used > 0 && used + h > H - 2 * m) { col++; used = 0 }
                            var ax = atRight ? W - m - colW - col * (colW + gap) : m + col * (colW + gap)
                            var ay = atBottom ? H - m - used - h : m + used
                            used += h + gap
                            if (name === dragging) continue
                            card.x = clamp(ax, 0, Math.max(0, W - card.width))
                            card.y = clamp(ay, 0, Math.max(0, H - h))
                        }
                        publish()
                    }
                    function queueLayout() { Qt.callLater(relayout) }
                    onWidthChanged: queueLayout()
                    onHeightChanged: queueLayout()
                    onVisibleChanged: queueLayout()
                    Connections {
                        target: backend
                        function onConfigChanged() { widgets.queueLayout() }
                        function onWidgetPositionsChanged() { widgets.queueLayout() }
                    }
                    Component.onCompleted: {
                        var map = cards()
                        for (var k in map) {
                            map[k].heightChanged.connect(queueLayout)
                            map[k].visibleChanged.connect(queueLayout)
                            grip.createObject(map[k], { name: k })
                        }
                        relayout()
                    }

                    // ručica za prevlačenje (samo u slobodnom rasporedu), gore desno na svakoj kartici
                    Component {
                        id: grip
                        // sloj preko cele kartice: samo prati miš (ne hvata klikove); ručica se vidi kad je miš na kartici
                        Item {
                            id: layer
                            property string name
                            readonly property Item card: parent
                            anchors.fill: parent
                            z: 20
                            visible: widgets.free
                            HoverHandler { id: cardHover }
                            Rectangle {
                                id: g
                                objectName: "widgetGrip"
                                anchors { right: parent.right; top: parent.top; margins: 5 }
                                width: 24; height: 20; radius: 5
                                visible: cardHover.hovered || gma.pressed
                                color: gma.containsMouse || gma.pressed ? widgets.al(widgets.c.border, 0.95) : widgets.al(widgets.c.bg, 0.9)
                                border.color: widgets.al(widgets.c.border, 0.95)
                                Text {
                                    anchors.centerIn: parent
                                    text: "⠿"
                                    color: widgets.c.fg
                                    font.pixelSize: 14
                                }
                                MouseArea {
                                    id: gma
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                                    drag.target: layer.card
                                    drag.threshold: 2
                                    drag.minimumX: 0
                                    drag.minimumY: 0
                                    drag.maximumX: widgets.width - layer.card.width
                                    drag.maximumY: widgets.height - layer.card.height
                                    onPressed: { widgets.dragging = layer.name; layer.card.z = 10 }
                                    onPositionChanged: if (pressed) Qt.callLater(widgets.publish)
                                    onReleased: {
                                        // poravnanje na 8 px; drugi widgeti ostaju gde su
                                        var c = layer.card
                                        c.x = widgets.clamp(Math.round(c.x / 8) * 8, 0, widgets.width - c.width)
                                        c.y = widgets.clamp(Math.round(c.y / 8) * 8, 0, widgets.height - c.height)
                                        c.z = 0
                                        widgets.dragging = ""
                                        backend.setWidgetPosition(layer.name, c.x, c.y)
                                    }
                                }
                                ToolTip.visible: gma.containsMouse && !gma.pressed
                                ToolTip.text: qsTr("Drag to move the widget")
                                ToolTip.delay: 600
                            }
                        }
                    }

                    // ── sat ──
                    Rectangle {
                        id: clockCard
                        visible: backend.clockWidget
                        width: 300
                        height: clockCol.implicitHeight + 28
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        property date now: new Date()
                        readonly property var days: [qsTr("Sunday"), qsTr("Monday"), qsTr("Tuesday"), qsTr("Wednesday"), qsTr("Thursday"), qsTr("Friday"), qsTr("Saturday")]
                        readonly property var months: [qsTr("January"), qsTr("February"), qsTr("March"), qsTr("April"), qsTr("May"), qsTr("June"), qsTr("July"), qsTr("August"), qsTr("September"), qsTr("October"), qsTr("November"), qsTr("December")]
                        Timer { interval: 1000; running: clockCard.visible; repeat: true; onTriggered: clockCard.now = new Date() }
                        Column {
                            id: clockCol
                            anchors.centerIn: parent
                            spacing: 2
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: Qt.formatTime(clockCard.now, "HH:mm")
                                color: widgets.c.fg
                                font.pixelSize: 54
                                font.weight: Font.Light
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                // %1 dan u nedelji, %2 dan u mesecu, %3 mesec: en „Friday, December 4“, sr „Petak, 4. decembar“
                                text: qsTr("%1, %3 %2").arg(clockCard.days[clockCard.now.getDay()]).arg(clockCard.now.getDate()).arg(clockCard.months[clockCard.now.getMonth()])
                                color: widgets.c.dim
                                font.pixelSize: 15
                            }
                        }
                    }

                    // ── vrijeme ──
                    Rectangle {
                        id: weatherCard
                        readonly property var w: backend.weather
                        readonly property bool has: w.city !== undefined
                        visible: backend.weatherWidget
                        width: 300
                        height: wCol.implicitHeight + 28
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        function deg(v) { return Math.round(v) + "°" }
                        function ago(s) {
                            if (s < 0) return ""
                            if (s < 90) return "upravo"
                            if (s < 3600) return qsTr("%1 min ago").arg(Math.round(s / 60))
                            return qsTr("%1 h ago").arg(Math.round(s / 3600))
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: backend.refreshWeather()
                        }
                        Column {
                            id: wCol
                            x: 16
                            y: 14
                            width: parent.width - 32
                            spacing: 8
                            Text {
                                visible: !weatherCard.has
                                width: parent.width
                                wrapMode: Text.Wrap
                                text: qsTr("Weather: waiting for data…\nNeeds internet and a city (Settings → Weather or WavePanel). Click to refresh.")
                                color: widgets.c.dim
                                font.pixelSize: 13
                            }
                            Row {
                                visible: weatherCard.has
                                spacing: 12
                                Item {
                                    width: 58; height: 58
                                    Image {
                                        id: wIcon
                                        anchors.fill: parent
                                        sourceSize: Qt.size(58, 58)
                                        source: weatherCard.has ? "image://icons/strict:" + encodeURIComponent(weatherCard.w.icon) : ""
                                    }
                                    Text {   // tema ikona nema vremenske ikone: simbol
                                        anchors.centerIn: parent
                                        visible: wIcon.status !== Image.Ready
                                        text: weatherCard.has ? weatherCard.w.symbol : ""
                                        font.pixelSize: 40
                                        color: widgets.c.fg
                                    }
                                }
                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    Text {
                                        text: weatherCard.has ? weatherCard.deg(weatherCard.w.temp) + weatherCard.w.units : ""
                                        color: widgets.c.fg
                                        font.pixelSize: 36
                                        font.weight: Font.Light
                                    }
                                    Text {
                                        // opis i dan stižu iz keša na engleskom (wavewm), prevode se ovde
                                        text: weatherCard.has ? qsTranslate("wavewm", weatherCard.w.description) : ""
                                        color: widgets.c.fg
                                        font.pixelSize: 14
                                    }
                                }
                            }
                            Text {
                                visible: weatherCard.has
                                width: parent.width
                                elide: Text.ElideRight
                                text: weatherCard.has ? weatherCard.w.city + " · " + qsTr("feels like %1").arg(weatherCard.deg(weatherCard.w.feels))
                                      + " · " + Math.round(weatherCard.w.humidity) + "%" : ""
                                color: widgets.c.dim
                                font.pixelSize: 12
                            }
                            Rectangle { visible: weatherCard.has; width: parent.width; height: 1; color: widgets.al(widgets.c.border, 0.8) }
                            Row {
                                visible: weatherCard.has
                                width: parent.width
                                Repeater {
                                    model: weatherCard.has ? weatherCard.w.daily.slice(1, 4) : []
                                    delegate: Column {
                                        required property var modelData
                                        width: wCol.width / 3
                                        spacing: 2
                                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTranslate("wavewm", modelData.day); color: widgets.c.dim; font.pixelSize: 12 }
                                        Item {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            width: 26; height: 26
                                            Image { id: dIcon; anchors.fill: parent; sourceSize: Qt.size(26, 26); source: "image://icons/strict:" + encodeURIComponent(modelData.icon) }
                                            Text { anchors.centerIn: parent; visible: dIcon.status !== Image.Ready; text: modelData.symbol; font.pixelSize: 18; color: widgets.c.fg }
                                        }
                                        Text {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            text: weatherCard.deg(modelData.max) + " / " + weatherCard.deg(modelData.min)
                                            color: widgets.c.fg
                                            font.pixelSize: 12
                                        }
                                    }
                                }
                            }
                            Text {
                                visible: weatherCard.has && weatherCard.w.age > 3 * 3600
                                text: qsTr("Data from %1 (offline?)").arg(weatherCard.ago(weatherCard.w.age))
                                color: widgets.c.dim
                                font.pixelSize: 11
                            }
                        }
                    }

                    // ── sistem: CPU, RAM, temperatura ──
                    Rectangle {
                        id: sysCard
                        readonly property var st: backend.stats
                        visible: backend.systemWidget
                        width: 300
                        height: 136
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        Row {
                            anchors.centerIn: parent
                            spacing: 18
                            Repeater {
                                model: [
                                    { label: "CPU", v: sysCard.st.cpu, max: 100, text: sysCard.st.cpu !== undefined ? Math.round(sysCard.st.cpu) + "%" : "…" },
                                    { label: "RAM", v: sysCard.st.ram, max: 100, text: sysCard.st.ram !== undefined ? Math.round(sysCard.st.ram) + "%" : "…" },
                                    { label: "Temp", v: sysCard.st.temp, max: 100,
                                      text: sysCard.st.temp !== undefined && sysCard.st.temp >= 0 ? Math.round(sysCard.st.temp) + "°" : "—" }
                                ]
                                delegate: Column {
                                    required property var modelData
                                    spacing: 4
                                    Item {
                                        width: 72; height: 72
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        Canvas {
                                            id: ring
                                            anchors.fill: parent
                                            readonly property real frac: modelData.v !== undefined && modelData.v >= 0 ? Math.min(1, modelData.v / modelData.max) : 0
                                            // preko 85 %: upozorenje (crveno), inače boja akcenta teme
                                            readonly property color arc: frac > 0.85 ? widgets.c.danger : widgets.c.accent
                                            onFracChanged: requestPaint()
                                            onArcChanged: requestPaint()
                                            onPaint: {
                                                var ctx = getContext("2d")
                                                ctx.reset()
                                                var r = width / 2 - 5
                                                ctx.lineWidth = 7
                                                ctx.lineCap = "round"
                                                ctx.strokeStyle = widgets.al(widgets.c.border, 0.7)
                                                ctx.beginPath(); ctx.arc(width / 2, height / 2, r, 0, 2 * Math.PI); ctx.stroke()
                                                if (frac > 0) {
                                                    ctx.strokeStyle = arc
                                                    ctx.beginPath()
                                                    ctx.arc(width / 2, height / 2, r, -Math.PI / 2, -Math.PI / 2 + 2 * Math.PI * frac)
                                                    ctx.stroke()
                                                }
                                            }
                                        }
                                        Text { anchors.centerIn: parent; text: modelData.text; color: widgets.c.fg; font.pixelSize: 16; font.bold: true }
                                    }
                                    Text { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.label; color: widgets.c.dim; font.pixelSize: 12 }
                                }
                            }
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 4
                            visible: !!sysCard.st.ramTotalGb
                            text: sysCard.st.ramTotalGb ? "RAM " + sysCard.st.ramUsedGb.toFixed(1) + " / " + sysCard.st.ramTotalGb.toFixed(1) + " GB" : ""
                            color: widgets.c.dim
                            font.pixelSize: 10
                        }
                    }

                    // ── Pomodoro ──
                    Rectangle {
                        id: pomoCard
                        readonly property var p: backend.pomodoro
                        visible: backend.pomodoroWidget
                        width: 300
                        height: pomoCol.implicitHeight + 24
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        readonly property bool work: p.phase === "work"
                        function mmss(s) { var m = Math.floor(s / 60); var r = s % 60; return (m < 10 ? "0" : "") + m + ":" + (r < 10 ? "0" : "") + r }
                        Column {
                            id: pomoCol
                            anchors.centerIn: parent
                            width: parent.width - 28
                            spacing: 6
                            Row {
                                width: parent.width
                                Text {
                                    width: parent.width / 2
                                    text: pomoCard.work ? qsTr("Pomodoro · work") : (pomoCard.p.phase === "long" ? qsTr("Long break") : qsTr("Break"))
                                    color: pomoCard.work ? widgets.c.fg : widgets.c.accent
                                    font.pixelSize: 13; font.bold: true
                                }
                                Text {
                                    width: parent.width / 2
                                    horizontalAlignment: Text.AlignRight
                                    text: qsTr("round %1/%2 · today %3").arg(pomoCard.p.round).arg(pomoCard.p.rounds).arg(pomoCard.p.doneToday)
                                    color: widgets.c.dim
                                    font.pixelSize: 12
                                }
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: pomoCard.mmss(pomoCard.p.remaining)
                                color: pomoCard.p.running ? widgets.c.fg : widgets.c.dim
                                font.pixelSize: 44
                                font.weight: Font.Light
                            }
                            Rectangle {
                                width: parent.width; height: 5; radius: 3
                                color: widgets.al(widgets.c.border, 0.7)
                                Rectangle {
                                    height: parent.height; radius: 3
                                    width: parent.width * (pomoCard.p.total > 0 ? 1 - pomoCard.p.remaining / pomoCard.p.total : 0)
                                    color: widgets.c.accent
                                }
                            }
                            Row {
                                anchors.horizontalCenter: parent.horizontalCenter
                                spacing: 8
                                Repeater {
                                    model: [
                                        { t: pomoCard.p.running ? qsTr("Pause") : (pomoCard.p.remaining < pomoCard.p.total ? qsTr("Resume") : qsTr("Start")), a: "toggle", main: true },
                                        { t: qsTr("Skip"), a: "skip" },
                                        { t: qsTr("Reset"), a: "reset" }
                                    ]
                                    delegate: Rectangle {
                                        required property var modelData
                                        width: 82; height: 28; radius: 8
                                        color: modelData.main ? widgets.c.accent : (bma.containsMouse ? widgets.al(widgets.c.border, 0.9) : "transparent")
                                        border.color: modelData.main ? widgets.c.accent : widgets.al(widgets.c.border, 0.9)
                                        Text {
                                            anchors.centerIn: parent
                                            text: modelData.t
                                            color: modelData.main ? "#ffffff" : widgets.c.fg
                                            font.pixelSize: 12
                                        }
                                        MouseArea {
                                            id: bma
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            onClicked: modelData.a === "toggle" ? pomoCard.p.toggle()
                                                     : modelData.a === "skip" ? pomoCard.p.skip() : pomoCard.p.reset()
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // ── odbrojavanje ──
                    Rectangle {
                        id: countCard
                        visible: backend.countdownWidget
                        width: 300
                        height: countCol.implicitHeight + 24
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        property double nowMs: Date.now()
                        readonly property double leftMs: backend.countdownTarget - nowMs
                        // u poslednjem danu sekunde, inače svakog minuta
                        Timer {
                            interval: countCard.leftMs > 0 && countCard.leftMs < 86400000 ? 1000 : 30000
                            running: countCard.visible; repeat: true; triggeredOnStart: true
                            onTriggered: countCard.nowMs = Date.now()
                        }
                        function two(n) { return (n < 10 ? "0" : "") + n }
                        function text() {
                            if (backend.countdownTarget <= 0) return "—"
                            var s = Math.floor(Math.abs(leftMs) / 1000)
                            var d = Math.floor(s / 86400), h = Math.floor(s % 86400 / 3600), m = Math.floor(s % 3600 / 60)
                            if (leftMs <= 0) return qsTr("It's here!")
                            if (d === 0) return two(h) + ":" + two(m) + ":" + two(s % 60)
                            return d + " d " + two(h) + " h " + two(m) + " min"
                        }
                        Column {
                            id: countCol
                            anchors.centerIn: parent
                            width: parent.width - 28
                            spacing: 4
                            Text {
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                elide: Text.ElideRight
                                text: backend.countdownLabel !== "" ? backend.countdownLabel : qsTr("Countdown")
                                color: widgets.c.dim
                                font.pixelSize: 14
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: countCard.text()
                                color: countCard.leftMs <= 0 && backend.countdownTarget > 0 ? widgets.c.accent : widgets.c.fg
                                font.pixelSize: 30
                                font.weight: Font.Light
                            }
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: backend.countdownTarget > 0
                                      ? Qt.formatDateTime(new Date(backend.countdownTarget), "d.M.yyyy. HH:mm")
                                      : qsTr("Set a date in Settings → Widgets")
                                color: widgets.c.dim
                                font.pixelSize: 11
                            }
                        }
                    }

                    // ── svetski sat ──
                    Rectangle {
                        id: worldCard
                        property var rows: []
                        function refresh() { rows = backend.worldTimes() }
                        visible: backend.worldWidget
                        width: 300
                        height: worldCol.implicitHeight + 24
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        Timer { interval: 5000; repeat: true; running: worldCard.visible; triggeredOnStart: true; onTriggered: worldCard.refresh() }
                        Connections { target: backend; function onConfigChanged() { worldCard.refresh() } }
                        Column {
                            id: worldCol
                            x: 14; y: 12
                            width: parent.width - 28
                            spacing: 6
                            Text { text: qsTr("World clock"); color: widgets.c.fg; font.pixelSize: 13; font.bold: true }
                            Text {
                                visible: worldCard.rows.length === 0
                                width: parent.width
                                text: qsTr("Add cities in Settings → Widgets.")
                                color: widgets.c.dim; font.pixelSize: 12; wrapMode: Text.Wrap
                            }
                            Repeater {
                                model: worldCard.rows
                                delegate: Item {
                                    required property var modelData
                                    width: worldCol.width
                                    height: 34
                                    Text {
                                        id: wName
                                        anchors { left: parent.left; top: parent.top; topMargin: 1 }
                                        text: modelData.name
                                        color: widgets.c.fg; font.pixelSize: 13; font.bold: true
                                        elide: Text.ElideRight
                                        width: parent.width - wTime.width - 10
                                    }
                                    Text {
                                        anchors { left: parent.left; top: wName.bottom }
                                        text: (modelData.night ? "☾ " : "☀ ") + modelData.diff
                                              + (modelData.day > 0 ? " · " + qsTr("tomorrow") : modelData.day < 0 ? " · " + qsTr("yesterday") : "")
                                        color: widgets.c.dim; font.pixelSize: 11
                                    }
                                    Text {
                                        id: wTime
                                        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                                        text: modelData.time
                                        color: modelData.night ? widgets.c.dim : widgets.c.fg
                                        font.pixelSize: 24; font.weight: Font.Light
                                    }
                                }
                            }
                        }
                    }

                    // ── smene ──
                    Rectangle {
                        id: shiftCard
                        property var days: []
                        function refresh() { days = backend.shiftsSet ? backend.shiftDays(7) : [] }
                        // „07–19“ / „izmena (po rasporedu: Dnevna)“
                        function label(d) {
                            var parts = []
                            if (d.time) parts.push(d.time)
                            if (d.override) parts.push(qsTr("changed, planned: %1").arg(d.plannedName.toLowerCase()))
                            return parts.join(" · ")
                        }
                        visible: backend.shiftsWidget
                        width: 300
                        height: shiftCol.implicitHeight + 24
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        Timer { interval: 60000; repeat: true; running: shiftCard.visible; triggeredOnStart: true; onTriggered: shiftCard.refresh() }
                        Connections { target: backend; function onConfigChanged() { shiftCard.refresh() } }
                        Column {
                            id: shiftCol
                            x: 14; y: 12
                            width: parent.width - 28
                            spacing: 8
                            Text { text: qsTr("Shifts"); color: widgets.c.fg; font.pixelSize: 13; font.bold: true }
                            Text {
                                visible: shiftCard.days.length === 0
                                width: parent.width
                                text: qsTr("Enter your rotation and start day in Settings → Widgets.")
                                color: widgets.c.dim; font.pixelSize: 12; wrapMode: Text.Wrap
                            }
                            Row {
                                visible: shiftCard.days.length > 0
                                spacing: 10
                                Rectangle {
                                    width: 44; height: 44; radius: 12
                                    color: shiftCard.days.length ? shiftCard.days[0].color : "transparent"
                                    Text {
                                        anchors.centerIn: parent
                                        text: shiftCard.days.length ? shiftCard.days[0].abbr : ""
                                        color: "#ffffff"; font.pixelSize: 18; font.bold: true
                                    }
                                }
                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    Text {
                                        text: shiftCard.days.length ? qsTr("Today: %1").arg(shiftCard.days[0].name) : ""
                                        color: widgets.c.fg; font.pixelSize: 15; font.bold: true
                                    }
                                    Text {
                                        text: shiftCard.days.length ? shiftCard.label(shiftCard.days[0]) : ""
                                        visible: text !== ""
                                        color: widgets.c.accent; font.pixelSize: 12
                                    }
                                    Text {
                                        text: shiftCard.days.length > 1 ? qsTr("Tomorrow: %1").arg(shiftCard.days[1].name)
                                              + (shiftCard.days[1].time ? " · " + shiftCard.days[1].time : "") : ""
                                        color: widgets.c.dim; font.pixelSize: 12
                                    }
                                }
                            }
                            Row {
                                visible: shiftCard.days.length > 0
                                spacing: 4
                                Repeater {
                                    model: shiftCard.days
                                    delegate: Column {
                                        required property var modelData
                                        width: 34
                                        spacing: 2
                                        Text {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            text: modelData.day
                                            color: modelData.today ? widgets.c.accent : widgets.c.dim
                                            font.pixelSize: 10; font.bold: modelData.today
                                        }
                                        Rectangle {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            width: 26; height: 26; radius: 13
                                            color: modelData.color
                                            opacity: modelData.today ? 1 : 0.8
                                            border.color: modelData.today ? widgets.c.fg : "transparent"
                                            border.width: 2
                                            Text {
                                                anchors.centerIn: parent
                                                text: modelData.abbr.length > 2 ? modelData.abbr.substring(0, 2) : modelData.abbr
                                                color: "#ffffff"; font.pixelSize: 11; font.bold: true
                                            }
                                            // dan promenjen ručno (zamena, godišnji…)
                                            Rectangle {
                                                visible: modelData.override
                                                anchors { right: parent.right; top: parent.top; margins: -2 }
                                                width: 9; height: 9; radius: 5
                                                color: widgets.c.accent
                                                border.color: widgets.c.bg; border.width: 1.5
                                            }
                                        }
                                        Text {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            text: modelData.num + "."
                                            color: widgets.c.dim; font.pixelSize: 10
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // ── tajmer za čaj ──
                    Rectangle {
                        id: teaCard
                        readonly property var t: backend.tea
                        property string doneText: ""
                        visible: backend.teaWidget
                        width: 300
                        height: teaCol.implicitHeight + 24
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        function mmss(s) { var m = Math.floor(s / 60); var r = s % 60; return m + ":" + (r < 10 ? "0" : "") + r }
                        Connections {
                            target: teaCard.t
                            function onFinished(title, body) { teaCard.doneText = "✓ " + title; doneClear.restart() }
                        }
                        Timer { id: doneClear; interval: 5 * 60000; onTriggered: teaCard.doneText = "" }
                        Column {
                            id: teaCol
                            x: 14; y: 12
                            width: parent.width - 28
                            spacing: 8
                            Item {
                                width: parent.width; height: 18
                                Text { text: qsTr("Tea"); color: widgets.c.fg; font.pixelSize: 13; font.bold: true }
                                Text {
                                    anchors.right: parent.right
                                    visible: teaCard.t.running
                                    text: teaCard.t.name
                                    color: widgets.c.accent; font.pixelSize: 12; font.bold: true
                                }
                            }
                            // odbrojavanje
                            Text {
                                visible: teaCard.t.running
                                anchors.horizontalCenter: parent.horizontalCenter
                                text: teaCard.mmss(teaCard.t.remaining)
                                color: widgets.c.fg; font.pixelSize: 38; font.weight: Font.Light
                            }
                            Rectangle {
                                visible: teaCard.t.running
                                width: parent.width; height: 5; radius: 3
                                color: widgets.al(widgets.c.border, 0.7)
                                Rectangle {
                                    height: parent.height; radius: 3
                                    width: parent.width * (teaCard.t.total > 0 ? 1 - teaCard.t.remaining / teaCard.t.total : 0)
                                    color: widgets.c.accent
                                }
                            }
                            Rectangle {
                                visible: teaCard.t.running
                                anchors.horizontalCenter: parent.horizontalCenter
                                width: 90; height: 28; radius: 8
                                color: cma.containsMouse ? widgets.al(widgets.c.border, 0.9) : "transparent"
                                border.color: widgets.al(widgets.c.border, 0.9)
                                Text { anchors.centerIn: parent; text: qsTr("Cancel"); color: widgets.c.fg; font.pixelSize: 12 }
                                MouseArea { id: cma; anchors.fill: parent; hoverEnabled: true; onClicked: teaCard.t.cancel() }
                            }
                            Text {
                                visible: !teaCard.t.running && teaCard.doneText !== ""
                                text: teaCard.doneText
                                color: widgets.c.accent; font.pixelSize: 13; font.bold: true
                            }
                            Text {
                                visible: !teaCard.t.running && backend.teaPresets.length === 0
                                width: parent.width
                                text: qsTr("Add teas in Settings → Widgets.")
                                color: widgets.c.dim; font.pixelSize: 12; wrapMode: Text.Wrap
                            }
                            // izbor čaja
                            Flow {
                                visible: !teaCard.t.running
                                width: parent.width
                                spacing: 6
                                Repeater {
                                    model: backend.teaPresets
                                    delegate: Rectangle {
                                        required property var modelData
                                        objectName: "teaPreset"
                                        width: (teaCol.width - 6) / 2; height: 34; radius: 8
                                        color: pma.containsMouse ? widgets.c.accent : widgets.al(widgets.c.border, 0.35)
                                        border.color: widgets.al(widgets.c.border, 0.9)
                                        Text {
                                            anchors.centerIn: parent
                                            text: modelData.name + " · " + modelData.minutes + " min"
                                            color: pma.containsMouse ? "#ffffff" : widgets.c.fg
                                            font.pixelSize: 12
                                        }
                                        MouseArea {
                                            id: pma
                                            anchors.fill: parent
                                            hoverEnabled: true
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: { teaCard.doneText = ""; teaCard.t.start(modelData.name, modelData.minutes * 60) }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // ── citat dana ──
                    Rectangle {
                        id: quoteCard
                        property int offset: 0
                        property var q: ({})
                        function refresh() { q = backend.quoteOfDay(offset) }
                        visible: backend.quoteWidget
                        width: 300
                        height: quoteCol.implicitHeight + 24
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        onOffsetChanged: refresh()
                        Timer { interval: 10 * 60000; repeat: true; running: quoteCard.visible; triggeredOnStart: true; onTriggered: quoteCard.refresh() }
                        Connections { target: backend; function onConfigChanged() { quoteCard.offset = 0; quoteCard.refresh() } }
                        HoverHandler { id: quoteHover }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: quoteCard.offset++
                        }
                        Column {
                            id: quoteCol
                            x: 14; y: 12
                            width: parent.width - 28
                            spacing: 6
                            Item {
                                width: parent.width; height: 16
                                Text { text: backend.quoteTitle; color: widgets.c.dim; font.pixelSize: 12; font.bold: true }
                                Text {
                                    anchors.right: parent.right
                                    visible: quoteHover.hovered
                                    text: qsTr("click = next")
                                    color: widgets.c.dim; font.pixelSize: 11
                                }
                            }
                            Text {
                                width: parent.width
                                text: quoteCard.q.text ? qsTr("“%1”").arg(quoteCard.q.text) : ""
                                color: widgets.c.fg
                                font.pixelSize: 15; font.italic: true
                                wrapMode: Text.Wrap
                                lineHeight: 1.1
                            }
                            Text {
                                visible: !!quoteCard.q.author
                                anchors.right: parent.right
                                text: "— " + (quoteCard.q.author || "")
                                color: widgets.c.dim; font.pixelSize: 12
                            }
                        }
                    }

                    // ── sticky beleška ──
                    Rectangle {
                        id: noteCard
                        readonly property var store: backend.note
                        readonly property bool themed: backend.noteColor === "theme"
                        readonly property var paper: ({ yellow: "#fff3a6", green: "#d3efcf", blue: "#d2e5f8", pink: "#f9d4e0" })
                        visible: backend.noteWidget
                        width: 300
                        height: 196
                        radius: 14
                        color: themed ? widgets.al(widgets.c.bg, 0.86) : paper[backend.noteColor]
                        border.color: themed ? widgets.al(widgets.c.border, 0.9) : Qt.darker(color, 1.12)
                        readonly property color ink: themed ? widgets.c.fg : "#3b3526"
                        Text {
                            id: noteTitle
                            x: 14; y: 10
                            text: qsTr("Note")
                            color: noteCard.ink
                            opacity: 0.6
                            font.pixelSize: 12; font.bold: true
                        }
                        Text {
                            anchors { right: parent.right; rightMargin: 14; verticalCenter: noteTitle.verticalCenter }
                            visible: noteArea.activeFocus
                            text: qsTr("Esc = done")
                            color: noteCard.ink
                            opacity: 0.5
                            font.pixelSize: 11
                        }
                        Flickable {
                            id: noteFlick
                            anchors { left: parent.left; right: parent.right; top: noteTitle.bottom; bottom: parent.bottom
                                      leftMargin: 8; rightMargin: 8; topMargin: 2; bottomMargin: 8 }
                            clip: true
                            contentWidth: width
                            contentHeight: noteArea.implicitHeight
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar { policy: noteFlick.contentHeight > noteFlick.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                            TextArea.flickable: TextArea {
                                id: noteArea
                                objectName: "noteArea"
                                text: noteCard.store.text
                                wrapMode: TextEdit.Wrap
                                color: noteCard.ink
                                placeholderText: qsTr("Click and type…")
                                placeholderTextColor: Qt.rgba(noteCard.ink.r, noteCard.ink.g, noteCard.ink.b, 0.45)
                                selectByMouse: true
                                selectionColor: widgets.c.accent
                                font.pixelSize: 14
                                background: null
                                leftPadding: 6; rightPadding: 6; topPadding: 4; bottomPadding: 4
                                // tastatura stiže tek kad WM da fokus prozoru radne površine
                                onPressed: { win.requestActivate(); forceActiveFocus() }
                                onTextChanged: if (activeFocus) noteCard.store.text = text
                                Keys.onEscapePressed: { noteCard.store.flush(); keys.forceActiveFocus() }
                                onActiveFocusChanged: if (!activeFocus) noteCard.store.flush()
                                Connections {
                                    target: noteCard.store
                                    // spoljna izmena fajla (dok ne kucaš ovde)
                                    function onTextChanged() { if (!noteArea.activeFocus) noteArea.text = noteCard.store.text }
                                }
                            }
                        }
                    }

                    // ── To-Do ──
                    Rectangle {
                        id: todoCard
                        readonly property var list: backend.todo
                        readonly property var shown: backend.todoShowDone ? list.items : list.items.filter(function (it) { return !it.done })
                        visible: backend.todoWidget
                        width: 300
                        height: todoCol.implicitHeight + 24
                        radius: 14
                        color: widgets.al(widgets.c.bg, 0.86)
                        border.color: widgets.al(widgets.c.border, 0.9)
                        Column {
                            id: todoCol
                            x: 14; y: 12
                            width: parent.width - 28
                            spacing: 6
                            Item {
                                width: parent.width; height: 18
                                Text {
                                    text: qsTr("To-do")
                                    color: widgets.c.fg
                                    font.pixelSize: 13; font.bold: true
                                }
                                Text {
                                    anchors.right: parent.right
                                    text: todoCard.list.openCount + todoCard.list.doneCount === 0 ? ""
                                          : qsTr("%n open", "", todoCard.list.openCount)
                                            + (todoCard.list.doneCount ? " · " + qsTr("%n done", "", todoCard.list.doneCount) : "")
                                    color: widgets.c.dim
                                    font.pixelSize: 12
                                }
                            }
                            Text {
                                visible: todoCard.shown.length === 0
                                width: parent.width
                                text: todoCard.list.doneCount > 0 && !backend.todoShowDone ? qsTr("All done.") : qsTr("No tasks yet. Add the first one below.")
                                color: widgets.c.dim
                                font.pixelSize: 12
                                wrapMode: Text.Wrap
                            }
                            Flickable {
                                id: todoFlick
                                width: parent.width
                                height: Math.min(todoRows.implicitHeight, 8 * 28)
                                visible: todoCard.shown.length > 0
                                contentHeight: todoRows.implicitHeight
                                clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                ScrollBar.vertical: ScrollBar { policy: todoFlick.contentHeight > todoFlick.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                                Column {
                                    id: todoRows
                                    width: todoFlick.width
                                    Repeater {
                                        model: todoCard.shown
                                        delegate: Item {
                                            id: row
                                            required property var modelData
                                            property bool editing: false
                                            width: todoRows.width
                                            height: Math.max(28, rowText.implicitHeight + 8)
                                            HoverHandler { id: rowHover }
                                            // kružić: završeno / otvoreno
                                            Rectangle {
                                                id: tick
                                                objectName: "todoTick"
                                                x: 2; anchors.verticalCenter: parent.verticalCenter
                                                width: 16; height: 16; radius: 8
                                                color: row.modelData.done ? widgets.c.accent : "transparent"
                                                border.color: row.modelData.done ? widgets.c.accent : widgets.c.dim
                                                border.width: 1.5
                                                Text {
                                                    anchors.centerIn: parent
                                                    visible: row.modelData.done
                                                    text: "✓"; color: "#ffffff"; font.pixelSize: 11; font.bold: true
                                                }
                                                MouseArea {
                                                    anchors.fill: parent; anchors.margins: -5
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: todoCard.list.toggle(row.modelData.id)
                                                }
                                            }
                                            Text {
                                                id: rowText
                                                visible: !row.editing
                                                anchors { left: tick.right; leftMargin: 10; right: delBtn.left; rightMargin: 4; verticalCenter: parent.verticalCenter }
                                                text: row.modelData.text
                                                color: row.modelData.done ? widgets.c.dim : widgets.c.fg
                                                font.strikeout: row.modelData.done
                                                font.pixelSize: 13
                                                wrapMode: Text.Wrap
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onDoubleClicked: { row.editing = true; win.requestActivate(); editField.forceActiveFocus(); editField.selectAll() }
                                                }
                                            }
                                            TextField {
                                                id: editField
                                                visible: row.editing
                                                anchors { left: tick.right; leftMargin: 6; right: parent.right; verticalCenter: parent.verticalCenter }
                                                text: row.modelData.text
                                                color: widgets.c.fg
                                                font.pixelSize: 13
                                                padding: 3
                                                background: Rectangle { radius: 5; color: widgets.al(widgets.c.bg, 0.9); border.color: widgets.c.accent }
                                                onAccepted: { row.editing = false; todoCard.list.edit(row.modelData.id, text); keys.forceActiveFocus() }
                                                Keys.onEscapePressed: { row.editing = false; keys.forceActiveFocus() }
                                                onActiveFocusChanged: if (!activeFocus && row.editing) { row.editing = false; todoCard.list.edit(row.modelData.id, text) }
                                            }
                                            Text {
                                                id: delBtn
                                                anchors { right: parent.right; rightMargin: 2; verticalCenter: parent.verticalCenter }
                                                text: "×"
                                                visible: !row.editing
                                                opacity: rowHover.hovered ? 1 : 0
                                                color: delMa.containsMouse ? widgets.c.danger : widgets.c.dim
                                                font.pixelSize: 17
                                                MouseArea {
                                                    id: delMa
                                                    anchors.fill: parent; anchors.margins: -4
                                                    hoverEnabled: true
                                                    cursorShape: Qt.PointingHandCursor
                                                    onClicked: todoCard.list.remove(row.modelData.id)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            // novi zadatak
                            TextField {
                                id: todoInput
                                objectName: "todoInput"
                                width: parent.width
                                placeholderText: qsTr("+ New task (Enter)")
                                placeholderTextColor: widgets.c.dim
                                color: widgets.c.fg
                                selectByMouse: true
                                font.pixelSize: 13
                                leftPadding: 8
                                background: Rectangle {
                                    radius: 7
                                    color: todoInput.activeFocus ? widgets.al(widgets.c.bg, 0.95) : "transparent"
                                    border.color: todoInput.activeFocus ? widgets.c.accent : widgets.al(widgets.c.border, 0.9)
                                }
                                onPressed: { win.requestActivate(); forceActiveFocus() }
                                onAccepted: if (todoCard.list.add(text)) { text = ""; todoFlick.contentY = Math.max(0, todoFlick.contentHeight - todoFlick.height) }
                                Keys.onEscapePressed: { text = ""; keys.forceActiveFocus() }
                            }
                            Text {
                                visible: todoCard.list.doneCount > 0
                                anchors.right: parent.right
                                text: qsTr("Clear completed")
                                color: clearMa.containsMouse ? widgets.c.accent : widgets.c.dim
                                font.pixelSize: 11
                                font.underline: clearMa.containsMouse
                                MouseArea {
                                    id: clearMa
                                    anchors.fill: parent; anchors.margins: -3
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: todoCard.list.clearDone()
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // ── Svojstva ────────────────────────────────────────────────────────────
    Window {
        id: propsWin
        property var props: ({})
        property string error: ""
        function load(id) { props = backend.properties(id); error = "" }
        function row(label, value) { return { label: label, value: value } }
        readonly property var rows: {
            var p = props, r = []
            if (!p.id) return r
            r.push(row(qsTr("Type"), p.type))
            if (p.mime) r.push(row(qsTr("MIME"), p.mime))
            r.push(row(qsTr("Location"), p.folder))
            if (p.launcher) r.push(row(qsTr("File"), p.fileName))
            if (p.symlink) r.push(row(qsTr("Points to"), p.target))
            r.push(row(qsTr("Size"), p.size))
            if (p.dir) r.push(row(qsTr("Contains"), p.contents))
            if (p.launcher) {
                r.push(row(qsTr("Command"), p.command))
                if (p.comment) r.push(row(qsTr("Description"), p.comment))
                r.push(row(qsTr("In terminal"), p.terminal ? qsTr("yes") : qsTr("no")))
            }
            r.push(row(qsTr("Modified"), p.modified))
            r.push(row(qsTr("Created"), p.created))
            r.push(row(qsTr("Accessed"), p.accessed))
            r.push(row(qsTr("Owner"), p.owner + " : " + p.group))
            r.push(row(qsTr("Permissions"), p.permissions))
            return r
        }

        title: qsTr("Properties — %1").arg(props.name || "")
        flags: Qt.Dialog
        width: 460
        height: content.implicitHeight + 32
        minimumWidth: 380
        color: "#1a1b26"
        visible: false

        Connections {
            target: backend
            function onPropertiesRequested(id) {
                propsWin.load(id)
                propsWin.show()
                propsWin.raise()
                propsWin.requestActivate()
            }
            // folder se promijenio (npr. preimenovanje spolja): osvježi ako stavka još postoji
            function onItemsChanged() {
                if (propsWin.visible && propsWin.props.id) {
                    var p = backend.properties(propsWin.props.id)
                    if (p.id) propsWin.props = p
                }
            }
        }

        Shortcut { sequence: "Escape"; onActivated: propsWin.close() }

        ColumnLayout {
            id: content
            anchors.fill: parent
            anchors.margins: 16
            spacing: 12

            RowLayout {
                spacing: 12
                Layout.fillWidth: true
                Image {
                    Layout.preferredWidth: 48
                    Layout.preferredHeight: 48
                    sourceSize: Qt.size(48, 48)
                    source: propsWin.props.icon ? "image://icons/" + encodeURIComponent(propsWin.props.icon) : ""
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4
                    TextField {
                        id: nameField
                        Layout.fillWidth: true
                        text: propsWin.props.name || ""
                        color: "white"
                        font.pixelSize: 15
                        readOnly: !propsWin.props.writable && !propsWin.props.launcher
                        background: Rectangle { color: "#1f2335"; radius: 4; border.color: propsWin.error === "" ? "#3b4261" : "#f7768e" }
                        onAccepted: {
                            var oldId = propsWin.props.id
                            var err = backend.rename(oldId, text)
                            if (err !== "") { propsWin.error = err; return }
                            // fajl/folder dobija novi id (ime), pokretač zadržava stari
                            propsWin.load(propsWin.props.launcher ? oldId : text.trim())
                        }
                    }
                    Label {
                        visible: propsWin.error !== ""
                        text: propsWin.error
                        color: "#f7768e"
                        font.pixelSize: 12
                    }
                    Label {
                        text: qsTr("Press Enter in the field to rename")
                        color: "#565f89"
                        font.pixelSize: 11
                    }
                }
            }

            Rectangle { Layout.fillWidth: true; height: 1; color: "#3b4261" }

            GridLayout {
                columns: 2
                columnSpacing: 14
                rowSpacing: 6
                Layout.fillWidth: true
                Repeater {
                    model: propsWin.rows
                    delegate: Label {
                        required property var modelData
                        required property int index
                        Layout.row: index
                        Layout.column: 0
                        Layout.alignment: Qt.AlignTop | Qt.AlignRight
                        text: modelData.label
                        color: "#7982a9"
                        font.pixelSize: 13
                    }
                }
                Repeater {
                    model: propsWin.rows
                    delegate: TextEdit {
                        required property var modelData
                        required property int index
                        Layout.row: index
                        Layout.column: 1
                        Layout.fillWidth: true
                        text: modelData.value || "—"
                        color: "#c0caf5"
                        font.pixelSize: 13
                        readOnly: true
                        selectByMouse: true
                        wrapMode: TextEdit.WrapAnywhere
                    }
                }
            }

            CheckBox {
                visible: propsWin.props.id !== undefined && !propsWin.props.dir
                text: propsWin.props.launcher ? qsTr("Allow launching (I trust this launcher)")
                                              : qsTr("Allow executing the file as a program")
                checked: !!propsWin.props.executable
                enabled: !!propsWin.props.writable
                palette.windowText: "#c0caf5"
                palette.base: "#1f2335"
                palette.text: "#7aa2f7"
                palette.mid: "#3b4261"
                onToggled: {
                    if (!backend.setExecutable(propsWin.props.id, checked)) propsWin.error = qsTr("The permission can't be changed.")
                    propsWin.load(propsWin.props.id)
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                Button {
                    text: qsTr("Close")
                    palette.button: "#3b4261"
                    palette.buttonText: "#c0caf5"
                    onClicked: propsWin.close()
                }
            }
        }
    }
}
