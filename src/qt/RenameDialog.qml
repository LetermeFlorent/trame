import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Dialog {
    id: root

    property var ui
    property var shell
    property int target: -1

    anchors.centerIn: Overlay.overlay
    modal: true
    title: ui.labels ? ui.labels.rename : ""

    function ask(id, name) {
        target = id
        field.text = name
        open()
        field.forceActiveFocus()
        field.selectAll()
    }

    onAccepted: shell.renameInstance(target, field.text)

    contentItem: TextField {
        id: field
        implicitWidth: 280
        onAccepted: root.accept()
    }

    footer: DialogButtonBox {
        Button {
            text: root.ui.labels ? root.ui.labels.apply : ""
            DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
        }
        Button {
            text: root.ui.cancel || ""
            DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
        }
    }
}
