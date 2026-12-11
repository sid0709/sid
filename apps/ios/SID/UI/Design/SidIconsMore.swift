import SwiftUI

// More icons of the browser, drawn like the others (24 x 24 lines, 1.8 thick, round ends): the ones the page tools, the
// reading tools, the tabs and the vault bring. `SidIcon` looks a name up here after its own icons.

let MORE_ICONS: [String: IconSpec] = [
    "print": IconSpec(paths: ["M7.5 8V4h9v4", rr(3.5, 8, 17, 8.5, 2.5), "M7.5 14h9v6h-9z"]),
    "camera": IconSpec(paths: [rr(3.5, 7, 17, 12.5, 3), circ(12, 13.2, 3.3), "M9 7l1-2.3h4L15 7"]),
    "translate": IconSpec(paths: [
        "M4 6.5h9M8.5 4.5v2M6 6.5c0 3.2 2.4 5.6 6 6.5M11 6.5c-.4 3.2-3 5.8-6.5 6.5", "M12.5 20l3.5-9 3.5 9M13.8 17h4.4",
    ]),
    "key": IconSpec(paths: [circ(8, 15.5, 3.5), "M10.6 13L19.5 4.2M16.2 7.5l2.4 2.4M13.6 10.1l1.9 1.9"]),
    "card": IconSpec(paths: [rr(3, 5.5, 18, 13, 2.5), "M3 10.2h18M6.5 15h4"]),
    "person": IconSpec(paths: [circ(12, 8.5, 3.5), "M5 20c.6-3.7 3.5-5.7 7-5.7s6.4 2 7 5.7"]),
    "layers": IconSpec(paths: ["M12 4l8.5 4.5L12 13 3.5 8.5z", "M3.5 12.5L12 17l8.5-4.5", "M3.5 16.5L12 21l8.5-4.5"]),
    "archive": IconSpec(paths: [rr(3.5, 4.5, 17, 4.5, 1.5), "M5.5 9v8.5a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V9M10 13h4"]),
    "qr": IconSpec(paths: [
        rr(3.5, 3.5, 6, 6, 1.3), rr(14.5, 3.5, 6, 6, 1.3), rr(3.5, 14.5, 6, 6, 1.3), "M14.5 14.5h2.5v2.5h-2.5zM20.5 14.5v.2M14.5 20.5h2.5M20.5 17.5v3",
    ]),
    "face": IconSpec(paths: [
        "M4 8V6.5A2.5 2.5 0 0 1 6.5 4H8M16 4h1.5A2.5 2.5 0 0 1 20 6.5V8M20 16v1.5a2.5 2.5 0 0 1-2.5 2.5H16M8 20H6.5A2.5 2.5 0 0 1 4 17.5V16",
        "M9 10v1.4M15 10v1.4M12 10v3.2h-1M9 15.6c1.8 1.4 4.2 1.4 6 0",
    ]),
    "image": IconSpec(paths: [rr(3.5, 4.5, 17, 15, 2.5), circ(9, 10, 1.6), "M4 17l5-4.5 4 3.5 3-2.5 4 3.5"]),
    "info": IconSpec(paths: [circ(12, 12, 8.5), "M12 11v5.2M12 7.9v.2"]),
    "pencil": IconSpec(paths: ["M4.5 19.5l1-4L16.8 4.2a2 2 0 0 1 2.9 2.9L8.4 18.4z", "M14.5 6.5l3 3"]),
    "speed": IconSpec(paths: ["M4.5 17a8 8 0 1 1 15 0", "M12 13l3.5-4", circ(12, 13.5, 1)]),
    "sparkles": IconSpec(paths: ["M12 4l1.6 4.4L18 10l-4.4 1.6L12 16l-1.6-4.4L6 10l4.4-1.6z", "M18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z"]),
    "cookie": IconSpec(paths: [
        "M20.5 12.5A8.5 8.5 0 1 1 11.5 3.5a3.5 3.5 0 0 0 4 4 3.5 3.5 0 0 0 5 5z", "M9 10v.2M8.5 15v.2M13.5 14.5v.2M15.5 17v.2",
    ]),
    "shield-check": IconSpec(paths: ["M12 3.5l7 2.6v5.4c0 4.3-2.8 7.4-7 9-4.2-1.6-7-4.7-7-9V6.1z", "M8.8 12l2.2 2.2 4.2-4.4"]),
    "arrow-up-left": IconSpec(paths: ["M17 17L7.5 7.5M7.5 15.5v-8h8"]),
    "rewind": IconSpec(paths: ["M11 7l-6 5 6 5zM19 7l-6 5 6 5z"], fill: true),
    "forward": IconSpec(paths: ["M13 7l6 5-6 5zM5 7l6 5-6 5z"], fill: true),
    "flip": IconSpec(paths: ["M4 8h13l-3-3M20 16H7l3 3"]),
    "puzzle": IconSpec(paths: [
        "M5.5 6.5h3.2a2 2 0 1 1 3.6 0h3.2a1 1 0 0 1 1 1v3.2a2 2 0 1 1 0 3.6v3.2a1 1 0 0 1-1 1h-3.2a2 2 0 1 0-3.6 0H5.5a1 1 0 0 1-1-1v-10a1 1 0 0 1 1-1z",
    ]),
    "bell": IconSpec(paths: ["M7 10.5a5 5 0 0 1 10 0v3.2l1.6 2.6a.6.6 0 0 1-.5.9H5.9a.6.6 0 0 1-.5-.9L7 13.7z", "M10 19.5a2 2 0 0 0 4 0"]),
]
