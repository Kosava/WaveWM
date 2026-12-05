import QtQuick
import QtQuick.Window

// Meni na mjestu pokazivača, sa podmenijima (kategorije → programi). Sve kolone su u jednom
// prozoru koji se širi kad se podmeni otvori; maska skriva prazan prostor (radi i bez kompozitora).
// Zatvara se pri izboru, Esc ili kliku van njega. Tastatura: ↑↓ izbor, → / Enter otvara, ← nazad.
Window {
    id: win
    readonly property int rowH: 30
    readonly property int sepH: 9
    readonly property int pad: 5
    readonly property int colW: 250
    readonly property int iconSize: 20

    // otvorene kolone: [{items, sx, sy}] u koordinatama ekrana; [0] je glavni meni
    property var cols: []
    // izabrani red po koloni (tastatura i miš)
    property var sel: []
    property rect screenG: Qt.rect(0, 0, 1280, 800)
    property bool openLeft: false

    function colHeight(items) {
        var h = 2 * pad
        for (var i = 0; i < items.length; ++i) h += items[i].separator ? sepH : rowH
        return h
    }
    function rowY(items, index) {
        var y = pad
        for (var i = 0; i < index; ++i) y += items[i].separator ? sepH : rowH
        return y
    }
    // granice prozora = unija kolona
    readonly property real minX: { var m = 1e9; for (var i = 0; i < cols.length; ++i) m = Math.min(m, cols[i].sx); return cols.length ? m : 0 }
    readonly property real minY: { var m = 1e9; for (var i = 0; i < cols.length; ++i) m = Math.min(m, cols[i].sy); return cols.length ? m : 0 }
    readonly property real maxX: { var m = 0; for (var i = 0; i < cols.length; ++i) m = Math.max(m, cols[i].sx + colW); return m }
    readonly property real maxY: { var m = 0; for (var i = 0; i < cols.length; ++i) m = Math.max(m, cols[i].sy + colHeight(cols[i].items)); return m }

    x: minX
    y: minY
    width: Math.max(1, maxX - minX)
    height: Math.max(1, maxY - minY)
    flags: Qt.Popup | Qt.FramelessWindowHint
    color: "transparent"
    visible: true
    title: "wavewm-menu"

    function updateMask() {
        var rects = []
        for (var i = 0; i < cols.length; ++i)
            rects.push({ x: cols[i].sx - minX, y: cols[i].sy - minY, w: colW, h: colHeight(cols[i].items) })
        backend.setMask(win, rects)
    }
    onColsChanged: Qt.callLater(updateMask)

    // otvori podmeni reda `index` u koloni `level` (zatvara dublje)
    function openSub(level, index) {
        var c = cols.slice(0, level + 1)
        var s = sel.slice(0, level + 1)
        s[level] = index
        var item = c[level].items[index]
        if (item && item.children && item.children.length > 0) {
            var h = colHeight(item.children)
            var sx = openLeft ? c[level].sx - colW + 4 : c[level].sx + colW - 4
            if (!openLeft && sx + colW > screenG.x + screenG.width) sx = c[level].sx - colW + 4
            if (openLeft && sx < screenG.x) sx = c[level].sx + colW - 4
            var sy = c[level].sy + rowY(c[level].items, index) - pad
            sy = Math.max(screenG.y, Math.min(sy, screenG.y + screenG.height - h))
            c.push({ items: item.children, sx: sx, sy: sy })
            s.push(-1)
        }
        sel = s
        cols = c
    }
    function activate(level, index) {
        var item = cols[level].items[index]
        if (!item || item.separator) return
        if (item.children && item.children.length > 0) {
            openSub(level, index)
            var s = sel.slice(); s[level + 1] = firstSelectable(cols[level + 1].items, 0, 1); sel = s
        } else if (item.command) {
            backend.run(item.command)
        }
    }
    function firstSelectable(items, from, dir) {
        for (var i = from; i >= 0 && i < items.length; i += dir) if (!items[i].separator) return i
        return -1
    }

    Component.onCompleted: {
        var p = backend.cursor()
        screenG = backend.screenGeometry()
        var h = colHeight(backend.items)
        var sx = Math.max(screenG.x, Math.min(p.x, screenG.x + screenG.width - colW))
        var sy = Math.max(screenG.y, Math.min(p.y, screenG.y + screenG.height - h))
        // blizu desne ivice: podmeniji se otvaraju ulijevo
        openLeft = sx + 2 * colW > screenG.x + screenG.width
        cols = [{ items: backend.items, sx: sx, sy: sy }]
        sel = [-1]
        requestActivate()
    }
    onVisibleChanged: if (!visible) Qt.quit()
    onActiveChanged: if (!active && visible) Qt.quit()

    Item {
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: Qt.quit()
        Keys.onPressed: (event) => {
            var level = win.cols.length - 1
            // aktivna kolona: najdublja koja ima izbor
            while (level > 0 && win.sel[level] < 0) level--
            var items = win.cols[level].items
            var cur = win.sel[level]
            var s = win.sel.slice()
            if (event.key === Qt.Key_Down) {
                var n = win.firstSelectable(items, cur + 1, 1); if (n < 0) n = win.firstSelectable(items, 0, 1)
                s[level] = n; win.sel = s
            } else if (event.key === Qt.Key_Up) {
                var u = win.firstSelectable(items, cur < 0 ? items.length - 1 : cur - 1, -1); if (u < 0) u = win.firstSelectable(items, items.length - 1, -1)
                s[level] = u; win.sel = s
            } else if (event.key === Qt.Key_Right || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                if (cur >= 0) win.activate(level, cur)
            } else if (event.key === Qt.Key_Left) {
                if (level > 0) { win.cols = win.cols.slice(0, level); win.sel = win.sel.slice(0, level) }
            } else {
                event.accepted = false      // Esc i ostalo ide dalje (Keys.onEscapePressed)
                return
            }
            event.accepted = true
        }

        Repeater {
            model: win.cols
            delegate: Rectangle {
                id: col
                required property var modelData
                required property int index
                readonly property int level: index
                x: modelData.sx - win.minX
                y: modelData.sy - win.minY
                width: win.colW
                height: win.colHeight(modelData.items)
                radius: 8
                color: "#1f2030"
                border.color: "#3b3d5c"
                border.width: 1

                Column {
                    anchors.fill: parent
                    anchors.margins: win.pad
                    Repeater {
                        model: col.modelData.items
                        delegate: Item {
                            id: row
                            required property var modelData
                            required property int index
                            readonly property bool hasSub: !!modelData.children && modelData.children.length > 0
                            readonly property bool current: win.sel[col.level] === index
                            width: parent.width
                            height: modelData.separator ? win.sepH : win.rowH
                            Rectangle {
                                visible: row.modelData.separator
                                anchors.verticalCenter: parent.verticalCenter
                                x: 8; width: parent.width - 16; height: 1
                                color: "#3b3d5c"
                            }
                            Rectangle {
                                visible: !row.modelData.separator
                                anchors.fill: parent
                                radius: 5
                                color: row.current ? "#5e7ad6" : (ma.containsMouse ? "#2b2e48" : "transparent")
                                Image {
                                    id: ico
                                    visible: !!row.modelData.icon
                                    x: 8
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: win.iconSize; height: win.iconSize
                                    sourceSize: Qt.size(win.iconSize, win.iconSize)
                                    source: row.modelData.icon ? "image://icons/" + encodeURIComponent(row.modelData.icon) : ""
                                    asynchronous: true
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: row.modelData.icon ? 8 + win.iconSize + 8 : 12
                                    width: parent.width - x - (row.hasSub ? 26 : 12)
                                    text: row.modelData.label
                                    color: row.current ? "white" : "#c0caf5"
                                    font.pixelSize: 14
                                    elide: Text.ElideRight
                                }
                                Text {
                                    visible: row.hasSub
                                    anchors.verticalCenter: parent.verticalCenter
                                    anchors.right: parent.right
                                    anchors.rightMargin: 10
                                    text: "›"
                                    color: row.current ? "white" : "#7982a9"
                                    font.pixelSize: 16
                                }
                            }
                            MouseArea {
                                id: ma
                                anchors.fill: parent
                                enabled: !row.modelData.separator
                                hoverEnabled: true
                                // prelazak mišem otvara podmeni (kratko čekanje da kos pokret ne zatvori susjedni)
                                onEntered: hoverTimer.restart()
                                onExited: hoverTimer.stop()
                                onClicked: win.activate(col.level, row.index)
                                Timer {
                                    id: hoverTimer
                                    interval: 120
                                    onTriggered: win.openSub(col.level, row.index)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
