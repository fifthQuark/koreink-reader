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
reader-go-to = Go to
# Top panel: the button to the previous chapter, beside the slider.
reader-previous-chapter = Previous chapter
# Top panel: the button to the next chapter, beside the slider.
reader-next-chapter = Next chapter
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
reader-this-book = This book
# Bottom panel: changes are kept for every book.
reader-all-books = All books
# Bottom panel: go back to the settings for all books.
reader-reset = Reset

# Text tab row: the font. Opens the list of fonts.
reader-font = Font
# Text tab row: the text size.
reader-size = Size
# Text tab: the text size, as in "12 pt". { $size } is a number.
reader-size-pt = { $size } pt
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
reader-between-lines = Between lines
# Spacing tab: line spacing in percent, as in "100%". { $percent } is a number.
reader-percent = { $percent }%
# Spacing tab row: space between words.
reader-between-words = Between words
# Spacing tab row: margins at the sides.
reader-side-margins = Side margins
# Spacing tab row: margins at the top and bottom.
reader-top-bottom = Top and bottom
# A choice of three for spacing and margins: less.
reader-small = Small
# A choice of three for spacing and margins: the usual.
reader-medium = Medium
# A choice of three for spacing and margins: more.
reader-large = Large

# Page tab row: the line under the page with the chapter and page number.
reader-status-line = Status line
# Style tab row: use the styles that come with the book.
reader-book-style = Book's own style
# Style tab row: use the fonts that come with the book.
reader-book-fonts = Book's own fonts
# Style tab row: break long words at line ends, with a hyphen.
reader-split-words = Split long words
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
reader-go-back = Back to where I was
# Go to page row: the first page.
reader-go-start = Start of the book
# Go to page row: where reading stopped last time.
reader-go-last-read = Last page read
# Go to page: a page number on a row, as in "Page 41". { $page } is a number.
reader-page-n = Page { $page }
