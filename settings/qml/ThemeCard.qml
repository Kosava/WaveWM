import QtQuick

// Pregled jedne teme: mali prozor sa gradijentom titlebara, naslovom i dugmadima kao u WM-u.
Item {
    id: card
    property var theme: ({})
    property bool selected: false
    signal clicked()

    width: 232
    height: 150

    Rectangle {                         // vanjski okvir izbora
        anchors.fill: parent
        radius: 10
        color: "transparent"
        border.width: card.selected ? 2 : 0
        border.color: theme.accent
    }

    Rectangle {                         // „prozor“ sa ivicom u boji akcenta
        id: win
        anchors.fill: parent
        anchors.margins: 6
        radius: Math.max(2, theme.radius)
        color: theme.bg
        border.width: 1
        border.color: theme.accent
        clip: true

        Rectangle {                     // titlebar
            id: bar
            width: parent.width
            height: 30
            gradient: Gradient {
                GradientStop { position: 0.0; color: theme.top }
                GradientStop { position: 1.0; color: theme.bottom }
            }
            Text {
                text: theme.name
                color: theme.text
                font.pixelSize: 12
                elide: Text.ElideRight
                width: Math.min(implicitWidth, parent.width - 100)
                x: theme.center ? Math.max(10, Math.min((parent.width - width) / 2, parent.width - 90 - width)) : 10
                anchors.verticalCenter: parent.verticalCenter
                horizontalAlignment: theme.center ? Text.AlignHCenter : Text.AlignLeft
            }
            Row {                       // dugmad: ikone ili krugovi, već prema temi
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                Repeater {
                    model: theme.icons ? ["–", "□", "✕"]
                                       : [theme.minColor, theme.maxColor, theme.closeColor]
                    delegate: Item {
                        width: 14; height: 14
                        Text {
                            visible: theme.icons
                            anchors.centerIn: parent
                            text: theme.icons ? modelData : ""
                            color: theme.text
                            font.pixelSize: 12
                        }
                        Rectangle {
                            visible: !theme.icons
                            anchors.centerIn: parent
                            width: 12; height: 12; radius: 6
                            color: theme.icons ? "transparent" : modelData
                        }
                    }
                }
            }
        }

        Column {                        // „sadržaj“ prozora
            anchors.top: bar.bottom
            anchors.topMargin: 12
            anchors.left: parent.left
            anchors.leftMargin: 12
            spacing: 7
            Rectangle { width: 120; height: 7; radius: 3; color: theme.fg }
            Rectangle { width: 170; height: 7; radius: 3; color: theme.fgDim }
            Rectangle { width: 90;  height: 7; radius: 3; color: theme.accent }
        }
        Rectangle {                     // neaktivna traka (kako izgleda prozor bez fokusa)
            anchors.bottom: parent.bottom
            width: parent.width
            height: 16
            color: theme.inactiveBar
            Text {
                anchors.centerIn: parent
                text: theme.dark ? "dark" : "light"
                color: theme.textInactive
                font.pixelSize: 9
            }
        }
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: card.clicked()
    }
}
