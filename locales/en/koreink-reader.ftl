# SPDX-License-Identifier: MIT OR Apache-2.0
# Text of Kore Ink's built-in reader. Every message has a comment saying where it appears.

# Status line, right side: the page shown and the number of pages. { $page } and { $pages } are numbers.
reader-page-of = { $page } of { $pages }
# Shown in place of the page when the book cannot be opened.
reader-cannot-open = This book cannot be opened.
# Shown in place of the page when the reader was started without a book.
reader-no-book = No book was given to open.
# Window title when the book has no title.
reader-untitled = Book

## The menu (Kore Ink's docs/17, ReaderMenu.png). It opens with a tap in the middle of the page.

# Top panel: the button that closes the book and goes back to Kore Ink's Books.
reader-back-to-books = Back to Books
# The back arrow on the menu's pages (Contents, Search, Go to, Font), for screen readers.
reader-back = Back
# Top panel tab: the book's chapters.
reader-contents = Contents
# Top panel tab: search the book.
reader-search = Search
# Top panel tab: go to a page.
reader-go-to = Go To
# Top panel: the button to the previous chapter, beside the slider.
reader-previous-chapter = Previous Chapter
# Top panel: the button to the next chapter, beside the slider.
reader-next-chapter = Next Chapter
# Top panel, under the slider, left: the chapter and how many pages of it are left. { $chapter } is its title, { $left } a number.
reader-chapter-left = { $left ->
    [0] { $chapter }, last page
    [one] { $chapter }, 1 page left
   *[other] { $chapter }, { $left } pages left
}
# Top panel, under the slider, right: the page shown. { $page } and { $pages } are numbers.
reader-page-x-of-y = Page { $page } of { $pages }

# Bottom panel tab: font, size, thickness and contrast.
reader-tab-text = Text
# Bottom panel tab: space between lines and words, and margins.
reader-tab-spacing = Spacing
# Bottom panel tab: the page's status line.
reader-tab-page = Page
# Bottom panel tab: the book's own style and fonts, and hyphenation.
reader-tab-style = Style
# Bottom panel: changes are kept for this book only.
reader-this-book = This Book
# Bottom panel: changes are kept for every book.
reader-all-books = All Books
# Bottom panel: go back to the settings for all books.
reader-reset = Reset

# Text tab row: the font. Opens the list of fonts.
reader-font = Font
# Text tab row: the text size.
reader-size = Size
# Text tab: the text size as a plain number, as in "22", in the same unit KOReader uses, so it
# has no unit after it. { $size } is a number.
reader-size-value = { $size }
# Text tab row: how thick the letters are drawn.
reader-thickness = Thickness
# Thickness, thinnest step.
reader-thickness-thin = Thin
# Thickness, second step.
reader-thickness-light = Light
# Thickness, the font as it is.
reader-thickness-normal = Normal
# Thickness, fourth step.
reader-thickness-medium = Medium
# Thickness, fifth step.
reader-thickness-bold = Bold
# Thickness, thickest step.
reader-thickness-heavy = Heavy
# Text tab row: how dark the letters are drawn.
reader-contrast = Contrast
# Contrast: lighter letters.
reader-contrast-softer = Softer
# Contrast: as the font is.
reader-contrast-normal = Normal
# Contrast: darker letters.
reader-contrast-darker = Darker
# Smaller, on the minus button of a row such as Size, for screen readers.
reader-less = Less
# Bigger, on the plus button of a row such as Size, for screen readers.
reader-more = More

# Spacing tab row: space between lines.
reader-between-lines = Between Lines
# Spacing tab: line spacing, word spacing and margins in percent, as in "100%". Margins are a
# percent of the page's width (sides) or height (top). { $percent } is a number.
reader-percent = { $percent }%
# Spacing tab row: space between words.
reader-between-words = Between Words
# Spacing tab row: margins at the sides.
reader-side-margins = Side Margins
# Spacing tab row: margins at the top and bottom.
reader-top-bottom = Top and Bottom

# Page tab row: the line under the page with the chapter and page number.
reader-status-line = Status Line
# Style tab row: use the styles that come with the book.
reader-book-style = Book's Own Style
# Style tab row: use the fonts that come with the book.
reader-book-fonts = Book's Own Fonts
# Style tab row: break long words at line ends, with a hyphen.
reader-split-words = Split Long Words
# A switch's on side.
reader-on = On
# A switch's off side.
reader-off = Off

# Title of the page that lists the fonts.
reader-fonts-title = Font
# Font list: the reader's own choice of font. { $font } is its name.
reader-font-default = { $font } (usual)

# Bottom of a long list: to the previous part.
reader-previous = Previous
# Bottom of a long list: to the next part.
reader-next = Next
# Bottom of a long list, middle: which part of how many. { $part } and { $parts } are numbers.
reader-part-of = { $part } of { $parts }

# Contents page, when the book has no contents.
reader-no-contents = This book has no list of contents.

# Search page: the field's hint.
reader-search-hint = Words to find
# Search page, while the book is searched.
reader-searching = Searching…
# Search page: how many places were found. { $places } and { $chapters } are numbers.
reader-found = { $places ->
    [0] Not found in this book.
    [one] 1 place in { $chapters ->
        [one] 1 chapter
       *[other] { $chapters } chapters
    }
   *[other] { $places } places in { $chapters ->
        [one] 1 chapter
       *[other] { $chapters } chapters
    }
}
# Search page: when there were more places than are shown. { $most } is a number.
reader-found-most = Only the first { $most } places are shown.

# Go to page: choose a page number.
reader-go-page = Page
# Go to page: choose how far into the book.
reader-go-percent = Percent
# Go to page: the number typed and the number of pages, as in "96 of 240". Only "of" and the number of pages show here; the typed number is beside it. { $pages } is a number.
reader-go-of = of { $pages }
# Go to page: after a percentage typed.
reader-go-percent-sign = %
# Go to page: the button that goes.
reader-go = Go
# Go to page: the key that removes the last digit, for screen readers.
reader-go-delete = Remove a digit
# Go to page row: back to the page before the last jump.
reader-go-back = Back to Where I Was
# Go to page row: the first page.
reader-go-start = Start of the Book
# Go to page row: where reading stopped last time.
reader-go-last-read = Last Page Read
# Go to page: a page number on a row, as in "Page 41". { $page } is a number.
reader-page-n = Page { $page }
# More page: heading of the group for reading settings.
reader-while-reading = While Reading
# More page row, and the title of its page: sending and fetching the reading place.
reader-sync = Sync My Place
# Sync My Place: what it does.
reader-sync-about = Keeps your place in each book on your own sync server, one that speaks KOReader Sync or CrossPoint Sync, so you can go on reading on another device. The same account works in KOReader.
# Sync My Place: the field for the own server's address.
reader-sync-address = Server Address
# Sync My Place: the fields of the account.
reader-sync-user = User Name
reader-sync-password = Password
# Sync My Place: buttons.
reader-sign-in = Sign In
reader-sync-create = Create Account
reader-sign-out = Sign Out
reader-sync-now = Sync Now
# Sync My Place: shown while the server is asked.
reader-sync-checking = Checking with the server…
# Sync My Place: after signing in.
reader-sync-signed-in = Signed in. Your place is sent as you read and fetched when a book opens.
# Sync My Place: when a field is empty.
reader-sync-fill-in = Fill in the server address, user name and password.
# Sync My Place: errors.
reader-sync-offline = The server could not be reached. Check Wi-Fi and the server address.
reader-sync-wrong = The user name or password is wrong.
reader-sync-taken = That user name is taken. Choose another, or sign in.
# Sync My Place: any other answer. { $code } is the server's answer, a number such as 500.
reader-sync-server-error = The server answered with an error ({ $code }).
# The server address does not start with https:// or http://.
reader-sync-bad-server = Enter a server address starting with https:// or http://.
# Words above the choice of how often the place is synced by itself while a book is open.
reader-sync-every = Sync by itself
# Choice: never by itself.
reader-sync-every-never = Never
# Choice: every so many minutes. { $minutes } is 15 or 30.
reader-sync-every-minutes = Every { $minutes } min
# Choice: every hour.
reader-sync-every-hour = Every Hour
# Setting row: send the place before the device sleeps.
reader-sync-on-sleep = Sync Before Sleep
# Tooltip and screen reader name of the eye in a password field.
reader-password-show = Show Password
reader-password-hide = Hide Password
# At the bottom of the page when a book opens. { $device } is the other device's name; { $page } a page number.
reader-sync-offer = You were on page { $page } on { $device }.
# Buttons of that question.
reader-sync-go = Go There
reader-sync-stay = Stay Here

# Top panel tab: highlights, notes and bookmarks.
reader-notes = Notes
# First row of the menu, for screen readers: bookmark the page shown.
reader-bookmark = Bookmark This Page
# The same button while the page has a bookmark.
reader-bookmark-remove = Remove Bookmark
# Notes page title.
reader-notes-title = Notes and Bookmarks
# Notes page: which entries to list.
reader-notes-all = All
reader-notes-highlights = Highlights
reader-notes-bookmarks = Bookmarks
# Notes page when there are none to list.
reader-notes-none = No notes or bookmarks yet. Hold a word to highlight it, or press the bookmark at the top of the menu.
# Second line of a highlight on the Notes page. { $chapter } is the chapter's title.
reader-mark-highlight = Highlight, { $chapter }
# The same when the book has no chapters.
reader-mark-highlight-plain = Highlight
# Second line of a bookmark on the Notes page. { $chapter } is the chapter's title.
reader-mark-bookmark = Bookmark, { $chapter }
# The same when the book has no chapters.
reader-mark-bookmark-plain = Bookmark
# Second line of a highlight with a note. { $note } is the note's first line.
reader-mark-note = Note: { $note }
# Button at the bottom of the Notes page.
reader-save-notes = Save Notes as a File
# The file's name, without ".md". { $title } is the book's title.
reader-notes-file = { $title } Notes
# A bookmark in that file.
reader-notes-bookmark-word = Bookmark
# On the Notes page after saving. { $file } is the file's name; { $folder } the folder's.
reader-notes-saved = Saved as { $file } in { $folder }.
# On the Notes page when the file could not be written.
reader-notes-not-saved = The notes could not be saved as a file.
# Panel for selected words: write a note.
reader-note = Note
# Panel for selected words: copy them.
reader-copy = Copy
# Panel for selected words: select up to the end of the sentence.
reader-more-words = More Words
# Panel for selected words: how the highlight is drawn.
reader-style-shaded = Shaded
reader-style-underline = Underline
reader-style-crossed = Crossed Out
# Panel for selected words: the colors, for screen readers.
reader-color-yellow = Yellow
reader-color-green = Green
reader-color-blue = Blue
reader-color-purple = Pink
reader-color-gray = Gray
# Panel for selected words: make the highlight.
reader-highlight = Highlight
# The same panel for a highlight already made.
reader-remove-highlight = Remove Highlight
# Note page title.
reader-note-title = Note
# Note page buttons.
reader-note-save = Save Note
reader-note-delete = Delete Note
# Footnote panel and other short panels on the page: close it.
reader-close = Close
# Footnote panel: go to where the note is in the book.
reader-note-go = Go to Note
# Button after following a link. { $page } is the page the link was on.
reader-link-back = Back to Page { $page }
# Panel for a link outside the book. { $address } is where it goes.
reader-link-web = This link goes to { $address }, outside the book.
# Button on that panel: copy the address.
reader-link-copy = Copy Address
# Look-up panel: the previous and next dictionary, for screen readers.
reader-dict-previous = Previous Dictionary
reader-dict-next = Next Dictionary
# Look-up panel, when the definition is for another form of the word. { $word } is that form.
reader-dict-shown-for = Showing { $word }
# Look-up panel when no dictionary is installed.
reader-dict-none-installed = No dictionary is installed yet. You can add one in Settings > Dictionaries.
# Look-up panel when the word is in none of them. { $word } is the word held.
reader-dict-not-found = { $word } is not in your dictionaries.
# Look-up panel button: this book's dictionaries.
reader-dictionaries = Dictionaries
# Page title, and its row in More.
reader-book-dictionaries = Dictionaries for This Book
# Under that title.
reader-book-dictionaries-about = Words are looked up in this order. Move one up to look in it first for this book. Settings > Dictionaries has the order for all books.
# How many words a dictionary has. { $words } is a number.
reader-dict-words = { $words } words
# Under a dictionary turned off in Settings.
reader-dict-off = Off in Settings
# Button on each dictionary, for screen readers.
reader-dict-up = Move Up
# Button: drop this book's own order.
reader-dict-use-kore-ink = Use the Order for All Books
# More page heading over this book's own settings.
reader-this-book-heading = This Book
# More row and page title: the book's status.
reader-status = Book Status
# The statuses, as Kore Ink's Library has them.
reader-status-not-started = Not Started
reader-status-reading = Reading
reader-status-paused = Paused
reader-status-finished = Finished
reader-status-did-not-finish = Did Not Finish
# At the bottom of the last page, after a page turn. { $title } is the book's title.
reader-end-ask = You reached the end of { $title }. Mark it as finished?
# Buttons of that question.
reader-end-not-yet = Not Yet
reader-end-finished = Mark Finished

# More page row, and the title of its page: the program's version and license.
reader-about = Kore Ink Reader
# About page: the version. { $version } is a number such as 0.1.0.
reader-about-version = Version { $version }
# About page: the license notice the GNU AGPL asks for.
reader-about-license = Kore Ink Reader is free software: you may share and change it under the GNU Affero General Public License, version 3. It comes with no warranty, as far as the law allows.
# About page: the parts it is built on.
reader-about-engine = Books are drawn by CREngine, KOReader's engine, under the GNU GPL, and SVG pictures by LunaSVG with KOReader's changes.
# About page: where the license texts are. { $folder } is a folder on the device.
reader-about-texts = The license texts, also those of every part built in, are in { $folder }.
# About page: where the source code is. { $address } is a web address.
reader-about-source = Source code: { $address }
# About page: the copyright notice.
reader-about-copyright = © 2026 Kore Ink contributors. CREngine © 1998–2009 Vadim Lopatin, CoolReader and KOReader contributors.

# Heading in More over the rows plugins add, and the title of the page with all of them.
reader-plugins = Plugins
# Button beside two plugin buttons: shows the others.
reader-plugins-more = More
# While a plugin has not answered yet. { $plugin } is its name.
reader-plugin-waiting = Waiting for { $plugin }…
# Button under that: do not wait any more.
reader-plugin-stop = Stop
# A plugin crashed or hung.
reader-plugin-stopped = { $plugin } stopped working. Your book is not affected.
# A plugin could not do it and did not say why.
reader-plugin-failed = { $plugin } could not do that.
reader-plugin-offline = { $plugin } could not connect. Check Wi-Fi.
# A plugin's list has nothing in it.
reader-plugin-empty = There is nothing here yet.
# The button that sends a plugin's form, when the plugin gives no words for it.
reader-plugin-send = Done
# A number field holds something else. { $field } is its label.
reader-plugin-number = Type a number in { $field }.
