Use `google-calendar.find_free_slots` for the Calendar FreeBusy request.

Pass `timeMin`, `timeMax` and a nonempty `items` array of objects with `id`.
Select the intended calendars explicitly; there is no implicit primary-calendar
insertion. Optional fields are `timeZone`, `groupExpansionMax` and
`calendarExpansionMax`, within the input schema bounds.

The handler posts this object to `/freeBusy` and returns the API object. It does
not compute a list of free slots. A qualified usage must inspect calendar errors
and busy intervals and derive the requested free intervals as a separate step.
Configured credentials and Calendar read scope are required. Report failures
without claiming availability; input validation or an HTTP response alone does
not prove that every calendar succeeded.
