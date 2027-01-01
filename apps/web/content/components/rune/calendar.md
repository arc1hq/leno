## API reference

| Call | Effect |
| --- | --- |
| [`Calendar::new`](./api/leno_rune_ui/calendar/struct.Calendar.html#method.new) | Takes the theme, a name and the options, which hold the rules. |
| [`week_numbers`](./api/leno_rune_ui/calendar/struct.Calendar.html#method.week_numbers) | Shows the ISO number of each week in front of it. |
| [`month_select`](./api/leno_rune_ui/calendar/struct.Calendar.html#method.month_select) | Puts lists of months and years in the heading. They need an overlay root. |
| [`slot`](./api/leno_rune_ui/calendar/struct.Calendar.html#method.slot) | Draws something small under the number of a day. |
| [`describe`](./api/leno_rune_ui/calendar/struct.Calendar.html#method.describe) | Says what the slot shows, for assistive technology. |
| [`build`](./api/leno_rune_ui/calendar/struct.Calendar.html#method.build) | Takes a `calendar::Model` and a handler. Pass each event to `Model::on` with the same options. |
| [`Model::on`](./api/leno_rune_ui/calendar/struct.Model.html#method.on) | Applies an event. Returns `true` when the value changed. |
| [`Model::show`](./api/leno_rune_ui/calendar/struct.Model.html#method.show) | Shows a month. |
| [`Model::reveal`](./api/leno_rune_ui/calendar/struct.Model.html#method.reveal) | Shows a day that was set elsewhere. |

The variant of the [`Value`](./api/leno/pattern/calendar/enum.Value.html) is the mode: `Single`, `Multiple` or `Range`. To refuse a day, put the last value back with `Model::set_value`.

[`Rules`](./api/leno/pattern/calendar/struct.Rules.html) say what can be picked:

| Rule | Effect |
| --- | --- |
| `min`, `max` | Sets the first and the last day to pick. |
| `unavailable` | Refuses days in between, such as the ones that are booked. People can still read them. |
| `across_unavailable` | Lets a range go over such days. Its ends are always available. |
| `min_days`, `max_days` | Sets the shortest and the longest range. |
| `limit` | Sets how many days people can pick in all. |
| `required` | Keeps the last selected day when it is pressed again. |
| `months` | Shows several months side by side. |
| `first_weekday` | Starts the week on another day than Sunday. |
| `status` | Disables the calendar, or lets people look around without picking. |

With several months, choose how many fit before you draw. Every month is as tall as six weeks, so nothing below it moves.

## Styling

A day is as large as a control, so density changes the whole calendar. Selected days use `accent`, and the days within a range `item_highlight`. Use `style_day` to restyle every day.

## Accessibility

The days are one grid with one Tab stop. Each says its full date, and whether it is today or not available. Turning the month and starting a range are announced.
