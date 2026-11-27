import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: root

    property var ui
    property var shell
    readonly property var prefs: ui.prefs || ({})
    readonly property var labels: ui.labels || ({})

    anchors.centerIn: Overlay.overlay
    modal: true
    title: labels.settings || ""

    onAboutToShow: {
        size.value = Math.round(prefs.fontSize)
        links.checked = prefs.detectLinks
        smooth.checked = prefs.smoothScroll
        confirmation.checked = prefs.confirmClose
    }
    onAccepted: shell.setPreferences(size.value, links.checked, smooth.checked, confirmation.checked)

    contentItem: ColumnLayout {
        spacing: 12

        RowLayout {
            Label {
                Layout.fillWidth: true
                text: root.labels.textSize || ""
            }
            SpinBox {
                id: size
                from: Math.ceil(root.prefs.fontMin || 6)
                to: Math.floor(root.prefs.fontMax || 48)
            }
        }
        Switch {
            id: links
            text: root.labels.detectLinks || ""
        }
        Switch {
            id: smooth
            text: root.labels.smoothScroll || ""
        }
        Switch {
            id: confirmation
            text: root.labels.confirmClose || ""
        }
    }

    footer: DialogButtonBox {
        Button {
            text: root.labels.apply || ""
            DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
        }
        Button {
            text: root.ui.cancel || ""
            DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
        }
    }
}
