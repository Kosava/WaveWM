// wavewm-polkit: potvrda administratorske radnje, izgledom kao zaključavanje ekrana (Win+L):
// zamućena i zatamnjena slika monitora, a u sredini kartica sa korisnikom i lozinkom.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Window {
    id: win
    visible: false
    title: qsTr("Authentication required — WaveWM")
    // preko celog monitora, van WM-a (kao wavewm-lock); geometriju postavlja main.cpp
    flags: Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint | Qt.X11BypassWindowManagerHint
    color: c.bg

    readonly property var c: agent.colors
    readonly property bool canSubmit: agent.active && !agent.busy
    readonly property var who: agent.identities.length > 0 ? agent.identities[Math.max(0, agent.identityIndex)] : null
    property bool caps: false

    function tint(hex, a) {
        const q = Qt.lighter(hex, 1.0)
        return Qt.rgba(q.r, q.g, q.b, a)
    }
    function mixc(a, b, t) {
        const x = Qt.lighter(a, 1.0), y = Qt.lighter(b, 1.0)
        return Qt.rgba(x.r * (1 - t) + y.r * t, x.g * (1 - t) + y.g * t, x.b * (1 - t) + y.b * t, 1)
    }
    function submit() {
        if (!canSubmit) return
        const text = pass.text
        pass.text = ""                       // polje se briše odmah, pre nego što pomoćnik odgovori
        agent.submit(text)
    }

    Connections {
        target: agent
        function onStateChanged() {
            if (!agent.active) { pass.text = ""; return }
            if (!agent.busy) pass.forceActiveFocus()
            win.caps = agent.capsLock()
        }
        function onWrongPassword() { pass.text = ""; shake.restart() }
    }

    // ── pozadina: zamućen ekran + boja teme (bez slike: gradijent teme) ─────────
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0; color: c.bgAlt }
            GradientStop { position: 1; color: c.bg }
        }
    }
    Image {
        anchors.fill: parent
        source: agent.backdrop > 0 ? "image://backdrop/" + agent.backdrop : ""
        cache: false
        smooth: true
        fillMode: Image.Stretch
    }
    Rectangle { anchors.fill: parent; color: tint(c.bg, 0.48) }
    Rectangle {      // blaga vinjeta: rubovi tamniji
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0.22) }
            GradientStop { position: 0.35; color: Qt.rgba(0, 0, 0, 0.0) }
            GradientStop { position: 0.7; color: Qt.rgba(0, 0, 0, 0.0) }
            GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.28) }
        }
    }
    MouseArea { anchors.fill: parent; onPressed: pass.forceActiveFocus() }   // klik pored kartice ne radi ništa

    // ── kartica ──────────────────────────────────────────────────────────────
    Item {
        id: cardBox
        width: 420
        height: card.height
        anchors.centerIn: parent
        property real shakeX: 0
        transform: Translate { x: cardBox.shakeX }

        SequentialAnimation {
            id: shake
            NumberAnimation { target: cardBox; property: "shakeX"; to: 14; duration: 50 }
            NumberAnimation { target: cardBox; property: "shakeX"; to: -12; duration: 70 }
            NumberAnimation { target: cardBox; property: "shakeX"; to: 7; duration: 60 }
            NumberAnimation { target: cardBox; property: "shakeX"; to: 0; duration: 50 }
        }

        readonly property real r: Math.max(10, Math.min(22, (c.radius || 10) * 1.6))
        Repeater {      // senka
            model: [[14, 0.05], [8, 0.07], [3, 0.10]]
            Rectangle {
                required property var modelData
                x: -modelData[0] + 6; y: -modelData[0] + 10
                width: card.width + 2 * modelData[0] - 12
                height: card.height + 2 * modelData[0] - 12
                radius: cardBox.r + modelData[0]
                color: Qt.rgba(0, 0, 0, modelData[1])
            }
        }

        Rectangle {
            id: card
            width: parent.width
            height: col.implicitHeight + 52
            radius: cardBox.r
            color: tint(c.bg, 0.9)
            border.width: 1
            border.color: mixc(c.border, c.fg, 0.12)

            ColumnLayout {
                id: col
                anchors.top: parent.top
                anchors.topMargin: 26
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.leftMargin: 30
                anchors.rightMargin: 30
                spacing: 0

                // avatar: slika korisnika ili početno slovo; katanac u uglu = traži se administrator
                Item {
                    Layout.alignment: Qt.AlignHCenter
                    width: 98; height: 98
                    Rectangle { anchors.fill: parent; radius: width / 2; color: tint(c.accent, 0.85) }
                    Rectangle {
                        anchors.centerIn: parent
                        width: 92; height: 92; radius: 46
                        color: mixc(c.accent, c.bg, 0.25)
                        visible: !photo.ready
                        Label {
                            anchors.centerIn: parent
                            text: who ? (who.name || who.user).charAt(0).toUpperCase() : ""
                            font.pixelSize: 33
                            font.bold: true
                            color: Qt.lighter(c.accent, 1.0).hslLightness > 0.6 ? "#202020" : "#ffffff"
                        }
                    }
                    Canvas {        // fotografija isečena u krug
                        id: photo
                        anchors.centerIn: parent
                        width: 92; height: 92
                        property string src: who && who.avatar ? who.avatar : ""
                        property bool ready: src !== "" && isImageLoaded(src)
                        onSrcChanged: { if (src !== "") loadImage(src); requestPaint() }
                        onImageLoaded: { ready = src !== "" && isImageLoaded(src); requestPaint() }
                        onPaint: {
                            const ctx = getContext("2d")
                            ctx.reset()
                            if (!ready) return
                            ctx.save()
                            ctx.beginPath()
                            ctx.arc(46, 46, 46, 0, 2 * Math.PI)
                            ctx.closePath()
                            ctx.clip()
                            ctx.drawImage(src, 0, 0, 92, 92)
                            ctx.restore()
                        }
                    }
                    Rectangle {     // katanac
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        width: 32; height: 32; radius: 16
                        color: c.bg
                        border.color: c.accent
                        border.width: 2
                        Item {
                            anchors.centerIn: parent
                            width: 14; height: 16
                            Rectangle { x: 3; y: 0; width: 8; height: 10; radius: 4; color: "transparent"; border.color: c.accent; border.width: 2 }
                            Rectangle { x: 0; y: 7; width: 14; height: 9; radius: 2; color: c.accent }
                        }
                    }
                }

                // ime (više korisnika: izbor ispod imena)
                Label {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 14
                    text: who ? who.name : ""
                    color: c.fg
                    font.pixelSize: 17
                    font.bold: true
                }
                Label {
                    id: switchUser
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 2
                    visible: agent.identities.length > 1
                    text: (who ? who.user : "") + "  ▾"
                    color: c.dim
                    font.pixelSize: 12
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: userMenu.open()
                    }
                    Menu {
                        id: userMenu
                        y: switchUser.height + 4
                        Repeater {
                            model: agent.identities
                            MenuItem {
                                required property var modelData
                                required property int index
                                text: modelData.display
                                onTriggered: agent.selectIdentity(index)
                            }
                        }
                    }
                }

                // šta se traži (poruka koju šalje polkitd) i ko traži
                Label {
                    Layout.fillWidth: true
                    Layout.topMargin: 12
                    text: agent.message
                    color: c.fg
                    opacity: 0.85
                    wrapMode: Text.Wrap
                    horizontalAlignment: Text.AlignHCenter
                    font.pixelSize: 13
                }
                Label {
                    Layout.fillWidth: true
                    Layout.topMargin: 6
                    visible: agent.caller !== ""
                    text: qsTr("Requested by: ") + agent.caller
                    color: c.dim
                    font.family: "monospace"
                    font.pixelSize: 11
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideMiddle
                }

                // polje za lozinku (kao na zaključavanju: zaobljeno, ivica u boji akcenta/greške)
                TextField {
                    id: pass
                    Layout.fillWidth: true
                    Layout.topMargin: 18
                    Layout.preferredHeight: 46
                    enabled: agent.active && !agent.busy
                    echoMode: agent.echo ? TextInput.Normal : TextInput.Password
                    passwordCharacter: "●"
                    horizontalAlignment: TextInput.AlignHCenter
                    inputMethodHints: Qt.ImhSensitiveData | Qt.ImhNoPredictiveText | Qt.ImhNoAutoUppercase | Qt.ImhHiddenText
                    // svoj natpis: Basic stil sakriva placeholder u centriranom polju koje ima fokus
                    Label {
                        anchors.centerIn: parent
                        visible: pass.length === 0
                        text: agent.busy ? qsTr("Checking…") : (agent.prompt !== "" ? agent.prompt : qsTr("Password"))
                        color: c.dim
                        font.pixelSize: 13
                        font.letterSpacing: 0        // razmak je samo za tačkice lozinke
                    }
                    color: c.fg
                    font.pixelSize: 15
                    font.letterSpacing: echoMode === TextInput.Password ? 3 : 0
                    selectByMouse: false
                    leftPadding: 22; rightPadding: 22
                    background: Rectangle {
                        radius: 23
                        color: tint(c.bgAlt, 0.95)
                        border.width: 2
                        border.color: agent.error !== "" ? c.danger : (agent.busy ? c.dim : c.accent)
                    }
                    Keys.onPressed: (e) => { win.caps = agent.capsLock() }
                    Keys.onReleased: (e) => { win.caps = agent.capsLock() }
                    onAccepted: win.submit()
                }

                // poruka ispod polja
                Label {
                    Layout.fillWidth: true
                    Layout.topMargin: 12
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    font.pixelSize: 12
                    font.bold: agent.error !== ""
                    text: agent.error !== "" ? agent.error
                        : agent.busy ? qsTr("Checking the password…")
                        : win.caps ? qsTr("⇪  Caps Lock is on")
                        : agent.info !== "" ? agent.info
                        : qsTr("Administrator authentication required")
                    color: agent.error !== "" ? c.danger : (win.caps ? mixc(c.accent, c.fg, 0.2) : c.dim)
                }
                Label {
                    Layout.alignment: Qt.AlignHCenter
                    visible: win.caps && agent.error !== ""
                    text: qsTr("⇪ Caps Lock")
                    color: mixc(c.accent, c.fg, 0.2)
                    font.pixelSize: 11
                }

                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 18
                    spacing: 12
                    Button {
                        id: cancelBtn
                        Layout.fillWidth: true
                        text: qsTr("Cancel")
                        onClicked: agent.cancel()
                        contentItem: Label { text: cancelBtn.text; color: c.fg; font.pixelSize: 14; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                        background: Rectangle { implicitHeight: 40; radius: 20; color: cancelBtn.down ? c.border : tint(c.bgAlt, 0.9); border.color: c.border }
                    }
                    Button {
                        id: okBtn
                        Layout.fillWidth: true
                        text: qsTr("Authenticate")
                        enabled: win.canSubmit
                        onClicked: win.submit()
                        contentItem: Label { text: okBtn.text; color: Qt.lighter(c.accent, 1.0).hslLightness > 0.6 ? "#202020" : "#ffffff"; font.pixelSize: 14; font.bold: true; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
                        background: Rectangle { implicitHeight: 40; radius: 20; color: okBtn.down ? Qt.darker(c.accent, 1.15) : c.accent; opacity: okBtn.enabled ? 1 : 0.55 }
                    }
                }
            }
        }
    }

    // pri dnu ekrana, kao na zaključavanju
    Label {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 40
        text: qsTr("Enter confirms  ·  Esc cancels") + (agent.waiting > 0 ? qsTr("  ·  %1 more waiting").arg(agent.waiting) : "")
              + "\n" + agent.actionId
        horizontalAlignment: Text.AlignHCenter
        color: c.fg
        opacity: 0.55
        font.pixelSize: 11
    }

    Shortcut { sequence: "Escape"; onActivated: agent.cancel() }
}
