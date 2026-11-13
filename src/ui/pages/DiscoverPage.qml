import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var game: app.state.selectedGame || null
    readonly property var related: app.state.recommendations || []
    readonly property bool looking: (app.state.busy || []).some(function (b) { return b.indexOf("game:") === 0; })
    readonly property int columns: Math.max(2, Math.floor((width + 16) / (184 + 16)))
    readonly property real tileWidth: (width - 16 * (columns - 1)) / columns
    spacing: 22

    XCard {
        Layout.fillWidth: true
        padding: 20
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            XField {
                id: placeInput
                objectName: "placeInput"
                Layout.fillWidth: true
                placeholderText: "Paste a Roblox game link or place ID"
                onAccepted: if (text.length > 0) app.send("lookupGame", {place: text})
            }
            XButton {
                text: "Look up"
                iconName: "search"
                primary: true
                busy: view.looking
                enabled: placeInput.text.length > 0
                onClicked: app.send("lookupGame", {place: placeInput.text})
            }
        }
        XLabel {
            text: "Experiences you look up are saved to your library."
            font.pixelSize: Theme.textSmall
        }
    }

    XCard {
        visible: !!view.game
        Layout.fillWidth: true
        padding: 20
        RowLayout {
            Layout.fillWidth: true
            spacing: 18
            Rectangle {
                Layout.preferredWidth: 96
                Layout.preferredHeight: 96
                radius: Theme.radius
                color: Theme.subtle
                clip: true
                Image {
                    anchors.fill: parent
                    source: view.game ? view.game.image || "" : ""
                    fillMode: Image.PreserveAspectCrop
                    asynchronous: true
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                XLabel {
                    text: view.game ? view.game.name : ""
                    color: Theme.fg
                    font.pixelSize: Theme.textTitle + 1
                    font.weight: Font.Bold
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    maximumLineCount: 1
                }
                XLabel {
                    text: view.game ? "By " + (view.game.creator || "unknown creator")
                                      + (view.game.playing !== undefined && view.game.playing !== null
                                         ? " · " + app.fmt(view.game.playing) + " playing when looked up" : "") : ""
                    Layout.fillWidth: true
                }
                RowLayout {
                    Layout.topMargin: 8
                    spacing: 8
                    XButton {
                        text: app.linux ? "Open Roblox" : "Play"
                        iconName: "play"
                        primary: true
                        enabled: app.canPlay
                        onClicked: app.play(view.game.placeId)
                    }
                    XButton {
                        text: "Details"
                        iconName: "info"
                        onClicked: app.openGame()
                    }
                    XButton {
                        text: "Similar experiences"
                        iconName: "compass"
                        quiet: true
                        busy: (app.state.busy || []).indexOf("recommendations") >= 0
                        onClicked: app.send("recommendations")
                    }
                }
            }
        }
    }

    Heading {
        visible: view.related.length > 0
        text: "Similar experiences"
    }
    Flow {
        visible: view.related.length > 0
        Layout.fillWidth: true
        spacing: 16
        Repeater {
            model: view.related
            delegate: ColumnLayout {
                id: tile
                required property var modelData
                width: view.tileWidth
                spacing: 8
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: width
                    radius: Theme.radius
                    color: Theme.subtle
                    clip: true
                    Image {
                        id: art
                        anchors.fill: parent
                        source: tile.modelData.image || ""
                        fillMode: Image.PreserveAspectCrop
                        asynchronous: true
                        sourceSize.width: 384
                    }
                    Text {
                        anchors.centerIn: parent
                        visible: art.status !== Image.Ready
                        text: (tile.modelData.name || "?").substring(0, 1).toUpperCase()
                        color: Qt.alpha(Theme.fg, 0.35)
                        font.family: Theme.fontFamily
                        font.pixelSize: 54
                        font.bold: true
                    }
                    HoverHandler { id: hover }
                    XButton {
                        anchors.centerIn: parent
                        visible: hover.hovered || activeFocus
                        primary: true
                        text: "Save"
                        iconName: "plus"
                        onClicked: app.send("saveRecommended", {id: tile.modelData.placeId})
                    }
                }
                XLabel {
                    text: tile.modelData.name || ""
                    color: Theme.fg
                    font.weight: Font.DemiBold
                    Layout.fillWidth: true
                    maximumLineCount: 1
                    elide: Text.ElideRight
                    wrapMode: Text.NoWrap
                }
                XLabel {
                    Layout.topMargin: -4
                    text: app.fmt(tile.modelData.playing) + " playing"
                    font.pixelSize: Theme.textSmall
                }
            }
        }
    }

    Heading {
        text: "On roblox.com"
        Layout.topMargin: 6
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 16
        Repeater {
            model: [
                {t: "Charts", d: "Roblox's own charts and sorts. Copy any game link back here.", i: "compass", to: "discover"},
                {t: "Avatar editor", d: "Change your look with your browser's Roblox sign-in.", i: "users", to: "avatar"},
                {t: "Trades", d: "Your trade inbox on Roblox.", i: "package", to: "trades"}
            ]
            delegate: XCard {
                required property var modelData
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                Layout.fillHeight: true
                padding: 18
                spacing: 8
                RowLayout {
                    spacing: 10
                    XIcon { name: modelData.i; size: 17 }
                    XLabel {
                        text: modelData.t
                        color: Theme.fg
                        font.weight: Font.DemiBold
                    }
                }
                XLabel {
                    text: modelData.d
                    font.pixelSize: Theme.textSmall
                    Layout.fillWidth: true
                }
                Item { Layout.fillHeight: true }
                XButton {
                    text: "Open in browser"
                    iconName: "external-link"
                    compact: true
                    onClicked: app.destination(modelData.to)
                }
            }
        }
    }
}
