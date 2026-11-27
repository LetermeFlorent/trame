import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import trame.ui

ApplicationWindow {
    id: window

    readonly property var ui: JSON.parse(core.snapshot || "{}")

    visible: true
    width: 960
    height: 600
    title: ui.title || "trame"
    palette.window: core.background
    palette.windowText: core.text
    palette.base: core.background
    palette.text: core.text
    palette.button: Qt.lighter(core.background, 1.25)
    palette.buttonText: core.text
    palette.highlight: core.accent
    palette.highlightedText: core.text

    onUiChanged: if (ui.quit === true) Qt.quit()

    Shell {
        id: core
        Component.onCompleted: start()
    }

    menuBar: MenuBar {
        id: bar

        Instantiator {
            model: JSON.parse(core.menus || "[]")
            delegate: Menu {
                id: menu
                required property var modelData
                title: modelData.title

                Instantiator {
                    model: menu.modelData.items
                    delegate: MenuItem {
                        required property var modelData
                        text: modelData.label
                        onTriggered: core.runCommand(modelData.index)
                    }
                    onObjectAdded: (index, object) => menu.insertItem(index, object)
                    onObjectRemoved: (index, object) => menu.removeItem(object)
                }
            }
            onObjectAdded: (index, object) => bar.insertMenu(index, object)
            onObjectRemoved: (index, object) => bar.removeMenu(object)
        }
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        Sidebar {
            Layout.fillHeight: true
            Layout.preferredWidth: ui.sidebar === "rail" ? 56 : 220
            visible: ui.sidebar !== "hidden"
            ui: window.ui
            shell: core
            onSettingsRequested: preferences.open()
            onRenameRequested: (id, name) => rename.ask(id, name)
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            TabStrip {
                Layout.fillWidth: true
                ui: window.ui
                shell: core
            }

            Item {
                id: terminalArea
                Layout.fillWidth: true
                Layout.fillHeight: true
                focus: true

                function place() {
                    const origin = mapToItem(null, 0, 0)
                    core.placeTerminal(origin.x, origin.y, width, height, Screen.devicePixelRatio)
                }

                onXChanged: Qt.callLater(place)
                onYChanged: Qt.callLater(place)
                onWidthChanged: Qt.callLater(place)
                onHeightChanged: Qt.callLater(place)
                Component.onCompleted: Qt.callLater(place)

                Keys.onPressed: event => {
                    core.keyPressed(event.key, event.text, event.modifiers)
                    event.accepted = true
                }
            }
        }
    }

    PreferencesDialog {
        id: preferences
        ui: window.ui
        shell: core
    }

    RenameDialog {
        id: rename
        ui: window.ui
        shell: core
    }

    readonly property bool modalOpen: confirm.visible || preferences.visible || rename.visible
    onModalOpenChanged: core.showTerminal(!modalOpen)

    Dialog {
        id: confirm
        anchors.centerIn: Overlay.overlay
        modal: true
        closePolicy: Popup.NoAutoClose
        title: window.ui.question ? window.ui.question.title : ""

        contentItem: Label {
            text: window.ui.question ? window.ui.question.body : ""
        }

        footer: DialogButtonBox {
            Button {
                text: window.ui.question ? window.ui.question.confirm : ""
                DialogButtonBox.buttonRole: DialogButtonBox.AcceptRole
            }
            Button {
                text: window.ui.cancel || ""
                DialogButtonBox.buttonRole: DialogButtonBox.RejectRole
            }
        }

        onAccepted: core.settleClosing(true)
        onRejected: core.settleClosing(false)
    }

    Binding {
        target: confirm
        property: "visible"
        value: !!window.ui.question
    }
}
