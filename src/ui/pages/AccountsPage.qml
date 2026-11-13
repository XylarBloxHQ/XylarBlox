import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var accounts: app.cfg.accounts || []
    readonly property bool adding: (app.state.busy || []).some(function (b) { return b.indexOf("account:") === 0; })
    spacing: 20

    XCard {
        Layout.fillWidth: true
        padding: 20
        XLabel {
            text: "Add a profile"
            color: Theme.fg
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        XLabel {
            Layout.fillWidth: true
            text: app.linux
                  ? "Each profile gets its own Roblox sign-in. Pick one before you play to switch accounts."
                  : "Profiles personalise XylarBlox. Roblox itself stays signed in with the account you last used there."
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            XField {
                id: usernameInput
                objectName: "usernameInput"
                Layout.fillWidth: true
                placeholderText: "Roblox username"
                maximumLength: 20
                onAccepted: if (text.length > 0) app.send("addAccount", {username: text})
            }
            XButton {
                text: "Add"
                iconName: "plus"
                primary: true
                busy: view.adding
                enabled: usernameInput.text.length >= 3
                onClicked: app.send("addAccount", {username: usernameInput.text})
            }
        }
    }

    XCard {
        visible: view.accounts.length > 0
        Layout.fillWidth: true
        padding: 8
        spacing: 0
        Repeater {
            model: view.accounts
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool active: app.cfg.activeAccount === modelData.id
                Layout.fillWidth: true
                implicitHeight: 68
                radius: Theme.radiusSmall
                color: rowHover.hovered ? Qt.alpha(Theme.subtle, 0.5) : "transparent"
                HoverHandler { id: rowHover }
                Rectangle {
                    visible: row.index > 0
                    anchors.top: parent.top
                    x: 12
                    width: parent.width - 24
                    height: 1
                    color: Theme.line
                }
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 14
                    Avatar {
                        name: row.modelData.displayName
                        size: 40
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        RowLayout {
                            spacing: 8
                            XLabel {
                                text: row.modelData.displayName
                                color: Theme.fg
                                font.pixelSize: Theme.textBody
                                font.weight: Font.DemiBold
                            }
                            Rectangle {
                                visible: row.active
                                implicitWidth: activeText.implicitWidth + 14
                                implicitHeight: 20
                                radius: 10
                                color: Qt.alpha(Theme.primary, 0.18)
                                Text {
                                    id: activeText
                                    anchors.centerIn: parent
                                    text: "In use"
                                    color: Theme.fg
                                    font.family: Theme.fontFamily
                                    font.pixelSize: 11
                                    font.weight: Font.DemiBold
                                }
                            }
                        }
                        XLabel {
                            text: "@" + row.modelData.username
                            font.pixelSize: Theme.textSmall
                        }
                    }
                    XButton {
                        visible: !row.active
                        text: "Use"
                        compact: true
                        onClicked: app.send("selectAccount", {id: row.modelData.id})
                    }
                    XButton {
                        text: "Remove " + row.modelData.displayName
                        iconOnly: true
                        compact: true
                        quiet: true
                        iconName: "trash-2"
                        onClicked: app.confirm({
                                                   heading: "Remove " + row.modelData.displayName + "?",
                                                   text: app.linux
                                                         ? "The profile disappears from XylarBlox. Its Roblox sign-in data stays on disk, so adding the same username again restores it."
                                                         : "The profile disappears from XylarBlox. Your Roblox account isn't affected.",
                                                   confirmText: "Remove",
                                                   danger: true,
                                                   action: "removeAccount",
                                                   payload: {id: row.modelData.id}
                                               })
                    }
                }
            }
        }
    }
    EmptyState {
        visible: view.accounts.length === 0
        iconName: "users"
        heading: "No profiles yet"
        description: app.linux
                     ? "Without a profile, Roblox uses one shared sign-in. Add a profile per account if you play on more than one."
                     : "You can play without one. Add your username to see your name here."
    }
    XCard {
        Layout.fillWidth: true
        padding: 20
        RowLayout {
            Layout.fillWidth: true
            spacing: 16
            XIcon { name: "log-in"; size: 20 }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                XLabel {
                    text: "Signing in"
                    color: Theme.fg
                    font.weight: Font.DemiBold
                }
                XLabel {
                    Layout.fillWidth: true
                    font.pixelSize: Theme.textSmall
                    text: "You sign in inside Roblox. XylarBlox only stores public usernames and never sees your password."
                }
            }
            XButton {
                text: "Open Roblox"
                iconName: "play"
                enabled: app.canPlay
                onClicked: app.send("openRuntime")
            }
        }
    }
}
