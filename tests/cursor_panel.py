# Lažni panel (Qt Quick, kao WavePanel) za cursor_theme_smoke.sh: levo dugme sa kursorom „ruka“,
# sredina Qt.ArrowCursor, desno bez sopstvenog kursora. Radi sa PySide6 ili PyQt6 (Qt >= 6.5: xcb-cursor).
import sys
try:
    from PySide6.QtGui import QGuiApplication
    from PySide6.QtQml import QQmlApplicationEngine
    from PySide6.QtCore import QByteArray
except ImportError:
    from PyQt6.QtGui import QGuiApplication
    from PyQt6.QtQml import QQmlApplicationEngine
    from PyQt6.QtCore import QByteArray
QML = b"""
import QtQuick
Window {
    x: 0; y: 0; width: 600; height: 40; visible: true; color: "#202020"
    flags: Qt.FramelessWindowHint | Qt.X11BypassWindowManagerHint
    Row { anchors.fill: parent
        Rectangle { width: 200; height: 40; color: "#304050"
            MouseArea { anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor } }
        Rectangle { width: 200; height: 40; color: "#405030"
            MouseArea { anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.ArrowCursor } }
        Rectangle { width: 200; height: 40; color: "#503040" }
    }
}
"""
app = QGuiApplication(sys.argv)
eng = QQmlApplicationEngine()
eng.loadData(QByteArray(QML))
sys.exit(app.exec())
