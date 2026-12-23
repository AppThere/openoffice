import RsoFfi

/// A menu entry with what its submenu holds.
public struct MenuNode: Identifiable {
    public let id: Int
    public let entry: UiMenuEntry
    public let children: [MenuNode]
}

/// The menus come over the FFI flat, each entry with its depth; SwiftUI wants them nested.
public enum MenuTree {
    public static func build(_ menu: UiMenu) -> [MenuNode] {
        var index = 0
        func level(_ depth: UInt32) -> [MenuNode] {
            var nodes: [MenuNode] = []
            while index < menu.entries.count, menu.entries[index].depth >= depth {
                let e = menu.entries[index]
                let id = index
                index += 1
                let children = e.kind == .submenu ? level(depth + 1) : []
                nodes.append(MenuNode(id: id, entry: e, children: children))
            }
            return nodes
        }
        return level(0)
    }

    public static func count(_ nodes: [MenuNode]) -> Int {
        nodes.reduce(0) { $0 + 1 + count($1.children) }
    }
}
