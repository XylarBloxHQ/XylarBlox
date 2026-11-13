import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var items: app.state.catalog ? app.state.catalog.items || [] : []
    readonly property bool searching: (app.state.busy || []).indexOf("catalog") >= 0
    property bool searched: false
    readonly property int columns: Math.max(2, Math.floor((width + 16) / (220 + 16)))
    readonly property real tileWidth: (width - 16 * (columns - 1)) / columns
    spacing: 20

    function search(cursor) {
        searched = true;
        app.send("catalog", {
                     keyword: keyword.text,
                     sort: sort.currentIndex,
                     category: collectibles.currentIndex === 1 ? 2 : 0,
                     cursor: cursor || ""
                 });
    }

    XCard {
        Layout.fillWidth: true
        padding: 20
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            XField {
                id: keyword
                Layout.fillWidth: true
                placeholderText: "Search hats, hair, clothing, bundles…"
                maximumLength: 100
                onAccepted: view.search()
            }
            XButton {
                text: "Search"
                iconName: "search"
                primary: true
                busy: view.searching
                onClicked: view.search()
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Segmented {
                id: collectibles
                options: ["All items", "Collectibles"]
                onActivated: if (view.searched) view.search()
            }
            ComboBox {
                id: sort
                model: ["Relevance", "Most favorited", "Best selling", "Newest", "Price: low to high", "Price: high to low"]
                Layout.preferredWidth: 200
                onActivated: if (view.searched) view.search()
            }
            Item { Layout.fillWidth: true }
            XButton {
                text: "Roblox Marketplace"
                iconName: "external-link"
                quiet: true
                onClicked: app.destination("catalog")
            }
        }
    }
    Flow {
        visible: view.items.length > 0
        Layout.fillWidth: true
        spacing: 16
        Repeater {
            model: view.items
            delegate: XCard {
                required property var modelData
                width: view.tileWidth
                padding: 16
                spacing: 4
                XLabel {
                    text: modelData.kind === "Bundle" ? "Bundle" : "Item"
                    font.pixelSize: 11
                }
                XLabel {
                    text: modelData.name
                    color: Theme.fg
                    font.pixelSize: Theme.textBody
                    font.weight: Font.DemiBold
                    Layout.fillWidth: true
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    Layout.preferredHeight: 38
                }
                XLabel {
                    text: modelData.creator || "Unknown creator"
                    font.pixelSize: Theme.textSmall
                    Layout.fillWidth: true
                    elide: Text.ElideRight
                    maximumLineCount: 1
                }
                RowLayout {
                    Layout.fillWidth: true
                    Layout.topMargin: 8
                    XLabel {
                        Layout.fillWidth: true
                        text: modelData.price === null ? "Not for sale" : modelData.price === 0 ? "Free" : app.fmt(modelData.price) + " Robux"
                        color: modelData.price === null ? Theme.muted : Theme.fg
                        font.weight: Font.DemiBold
                    }
                    XButton {
                        text: "View on Roblox"
                        iconName: "external-link"
                        iconOnly: true
                        compact: true
                        onClicked: app.send("openItem", {id: modelData.id, kind: modelData.kind})
                    }
                }
            }
        }
    }
    EmptyState {
        visible: view.items.length === 0
        iconName: "package"
        heading: view.searching ? "Searching…" : view.searched ? "No results" : "Search the avatar shop"
        description: view.searched ? "Try a different word or switch between all items and collectibles."
                                   : "Results come straight from Roblox. Buying happens on roblox.com."
    }
    XButton {
        Layout.alignment: Qt.AlignHCenter
        visible: !!(app.state.catalog && app.state.catalog.next)
        text: "More results"
        iconName: "chevron-right"
        onClicked: view.search(app.state.catalog.next)
    }
}
