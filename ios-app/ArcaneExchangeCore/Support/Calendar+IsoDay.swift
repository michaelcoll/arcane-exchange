import Foundation

package extension Calendar {
    /// `YYYY-MM-DD` of `date`, read in this calendar's time zone.
    func isoDay(_ date: Date) -> String {
        let day = dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", day.year!, day.month!, day.day!)
    }
}
