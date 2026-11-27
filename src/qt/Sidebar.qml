import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Pane {
    id: root

    property var ui
    property var shell

    signal settingsRequested()
    signal renameRequested(int id, string name)
    readonly property bool rail: width < 100

    padding: 0

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: 6

            Label {
                Layout.fillWidth: true
                visible: !root.rail
                text: Qt.application.name
                font.bold: true
            }
            ToolButton {
                Layout.alignment: Qt.AlignHCenter
                visible: !root.rail
                text: "\u2699"
                ToolTip.visible: hovered
                ToolTip.text: root.ui.labels ? root.ui.labels.settings : ""
                onClicked: root.settingsRequested()
            }
            ToolButton {
                Layout.alignment: Qt.AlignHCenter
                text: "+"
                onClicked: root.shell.runCommand(root.ui.newInstance)
            }
        }

        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: root.ui.instances || []
            currentIndex: root.ui.active

            delegate: ItemDelegate {
                id: row
                required property var modelData
                required property int index
                width: ListView.view.width
                highlighted: index === root.ui.active
                onClicked: root.shell.activateInstance(modelData.id)

                contentItem: RowLayout {
                    spacing: 10

                    Rectangle {
                        implicitWidth: 28
                        implicitHeight: 28
                        radius: 14
                        color: row.modelData.fill || row.palette.mid

                        Label {
                            anchors.centerIn: parent
                            text: row.modelData.letter || ""
                            color: row.modelData.ink || row.palette.windowText
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: !root.rail
                        text: row.modelData.name
                        elide: Text.ElideRight
                    }
                    Label {
                        visible: !root.rail
                        opacity: 0.6
                        text: row.modelData.count
                    }
                }

                TapHandler {
                    acceptedButtons: Qt.RightButton
                    onTapped: rowMenu.popup()
                }

                Menu {
                    id: rowMenu
                    MenuItem {
                        text: root.ui.labels ? root.ui.labels.rename : ""
                        onTriggered: root.renameRequested(row.modelData.id, row.modelData.name)
                    }
                    MenuItem {
                        text: root.ui.closeLabel
                        onTriggered: root.shell.closeInstance(row.modelData.id)
                    }
                }
            }
        }
    }
}
