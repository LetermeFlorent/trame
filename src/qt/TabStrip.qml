import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

RowLayout {
    id: root

    property var ui
    property var shell
    readonly property var tabs: ui.tabs || []

    spacing: 0

    TabBar {
        id: bar
        Layout.fillWidth: true

        Repeater {
            model: root.tabs

            delegate: TabButton {
                id: button
                required property var modelData
                width: Math.max(120, implicitWidth)
                onClicked: root.shell.activateTab(modelData.id)

                contentItem: RowLayout {
                    Label {
                        Layout.fillWidth: true
                        text: button.modelData.title
                        elide: Text.ElideRight
                    }
                    BusyIndicator {
                        visible: button.modelData.working
                        running: visible
                        implicitWidth: 16
                        implicitHeight: 16
                    }
                    ToolButton {
                        text: "\u00d7"
                        implicitWidth: 24
                        implicitHeight: 24
                        onClicked: root.shell.closeTab(button.modelData.id)
                    }
                }
            }
        }
    }

    Binding {
        target: bar
        property: "currentIndex"
        value: root.tabs.findIndex(tab => tab.current)
    }

    ToolButton {
        text: "+"
        onClicked: root.shell.runCommand(root.ui.newTab)
    }
}
