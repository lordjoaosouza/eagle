struct PendingEvents {
    private var events: [RemoteEvent] = []

    var isEmpty: Bool { events.isEmpty }

    mutating func add(_ event: RemoteEvent) {
        switch (events.last, event) {
        case (.move, .move):
            events[events.count - 1] = event
        case let (.scroll(distance), .scroll(more)):
            events[events.count - 1] = .scroll(distance + more)
        default:
            events.append(event)
        }
    }

    mutating func takeAll() -> [RemoteEvent] {
        defer { events = [] }
        return events
    }
}
