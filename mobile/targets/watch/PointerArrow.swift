import SwiftUI

struct PointerArrow: View {
    private static let size = CGSize(width: 12, height: 18)
    private static let outline: CGFloat = 2.5

    var body: some View {
        ArrowShape()
            .stroke(.white, style: .init(lineWidth: PointerArrow.outline, lineJoin: .round))
            .overlay { ArrowShape().fill(.black) }
            .frame(width: PointerArrow.size.width, height: PointerArrow.size.height)
    }
}

private struct ArrowShape: Shape {
    private static let corners = [
        CGPoint(x: 0, y: 0), CGPoint(x: 1, y: 0.62), CGPoint(x: 0.57, y: 0.65),
        CGPoint(x: 0.82, y: 0.95), CGPoint(x: 0.6, y: 1), CGPoint(x: 0.37, y: 0.7),
        CGPoint(x: 0, y: 0.87),
    ]

    func path(in rect: CGRect) -> Path {
        Path { path in
            path.addLines(
                ArrowShape.corners.map {
                    CGPoint(x: rect.minX + $0.x * rect.width, y: rect.minY + $0.y * rect.height)
                })
            path.closeSubpath()
        }
    }
}
