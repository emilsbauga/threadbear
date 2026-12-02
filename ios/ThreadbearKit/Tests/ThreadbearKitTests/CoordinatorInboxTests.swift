import Foundation
import Testing
@testable import ThreadbearKit

@Suite struct CoordinatorInboxTests {
    @Test func coordinatorsKeepTheirSectionAcrossWaitStatesAndStars() {
        let now = Date.now
        let asleep = PhoneThread(threadId: "a", title: "A", lastActivityAt: now, waitState: "hibernating", coordinatorProjectId: "p_a")
        let asking = PhoneThread(threadId: "b", title: "Beta coordinator", needsYou: true, lastActivityAt: now, waitState: "card", coordinatorProjectId: "p_b")
        let starred = PhoneThread(threadId: "s", title: "Starred coordinator", lastActivityAt: now, starredAt: now, waitState: "hibernating", coordinatorProjectId: "p_s")
        let archived = PhoneThread(threadId: "c", title: "C", lastActivityAt: now, archivedAt: now, coordinatorProjectId: "p_c")
        let scheduled = PhoneThread(threadId: "d", title: "D", lastActivityAt: now, waitState: "scheduled", coordinatorProjectId: "p_d")
        let sections = InboxSections.build([asking, archived, asleep, starred, scheduled], now: now)
        #expect(sections.coordinators.map(\.threadId) == ["a", "b", "d", "s"])
        #expect(sections.starred.isEmpty)
        #expect(sections.inbox.isEmpty)
        #expect(sections.scheduled.isEmpty)
        #expect(sections.running.isEmpty)
        #expect(sections.needsYouCount == 1)
        #expect(!sections.isEmpty && !sections.isInboxZero)
        #expect(ThreadSearch("Beta coordinator", sections: sections, hibernating: [], archived: []).coordinators.map(\.threadId) == ["b"])
        #expect(InboxSections.hibernating(scheduled: sections.scheduled, snoozed: [asleep], wakes: [:]).isEmpty)
        #expect(PhoneSection.allCases.first == .coordinators)
    }

    @Test func malformedMetadataDoesNotDropTheThread() throws {
        let base = #"{"threadId":"t","runnerId":"mac","title":"t","cwd":"~","accountId":"a","provider":"claude","status":"idle","needsYou":false,"unread":false,"preview":"","lastActivityAt":0"#
        for value in ["null", "12", "{}", #""""#, #""  ""#] {
            let row = try JSONDecoder().decode(PhoneThread.self, from: Data((base + ",\"coordinatorProjectId\":" + value + "}").utf8))
            #expect(row.coordinatorProjectId == nil)
            #expect(InboxSections.build([row], now: .now).inbox.map(\.threadId) == ["t"])
        }
        let old = try JSONDecoder().decode(PhoneThread.self, from: Data((base + "}").utf8))
        #expect(old.coordinatorProjectId == nil)
    }
}
