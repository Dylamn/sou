# sou

A personal tool for one person to track where their money goes, in euros.

## Language

**Expense**:
Money spent on one occasion, recorded with a Date, an Amount, a Category and a Label.
_Avoid_: Transaction, purchase, spending, entry

**Amount**:
A strictly positive sum of money in euros, exact to the cent.
_Avoid_: Price, value, sum

**Category**:
A group of Expenses of the same kind (e.g. Groceries, Rent), defined by the user. Categories are flat: a Category never contains another.
_Avoid_: Tag, type, bucket

**Label**:
The short text that says what an Expense was for (e.g. "Weekly shop").
_Avoid_: Description, name, note, title

**Date**:
The calendar day an Expense happened, not the day it was recorded.
_Avoid_: Timestamp, recorded date

**Report**:
The total spent per Category over one calendar month, with each Category's share of that month's total.
_Avoid_: Summary, stats, dashboard
