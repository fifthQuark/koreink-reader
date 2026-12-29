# SPDX-License-Identifier: MIT OR Apache-2.0
# Hebrew. A first translation by Claude, to be checked by a person who speaks Hebrew (Kore Ink's docs/15).
reader-page-of = { $page } מתוך { $pages }
reader-cannot-open = אי אפשר לפתוח את הספר הזה.
reader-no-book = לא ניתן ספר לפתיחה.
reader-untitled = ספר
reader-back-to-books = חזרה לספרים
reader-back = חזרה
reader-contents = תוכן העניינים
reader-search = חיפוש
reader-go-to = מעבר אל
reader-previous-chapter = הפרק הקודם
reader-next-chapter = הפרק הבא
reader-chapter-left = { $left ->
    [0] { $chapter }, הדף האחרון
    [one] { $chapter }, נשאר דף אחד
   *[other] { $chapter }, נשארו { $left } דפים
}
reader-page-x-of-y = דף { $page } מתוך { $pages }
reader-tab-text = טקסט
reader-tab-spacing = ריווח
reader-tab-page = דף
reader-tab-style = סגנון
reader-this-book = הספר הזה
reader-all-books = כל הספרים
reader-reset = איפוס
reader-font = גופן
reader-size = גודל
reader-size-value = { $size }
reader-thickness = עובי
reader-thickness-thin = דק
reader-thickness-light = קל
reader-thickness-normal = רגיל
reader-thickness-medium = בינוני
reader-thickness-bold = מודגש
reader-thickness-heavy = כבד
reader-contrast = ניגודיות
reader-contrast-softer = רכה יותר
reader-contrast-normal = רגילה
reader-contrast-darker = כהה יותר
reader-less = פחות
reader-more = יותר
reader-between-lines = בין שורות
reader-percent = %{ $percent }
reader-between-words = בין מילים
reader-side-margins = שוליים בצדדים
reader-top-bottom = למעלה ולמטה
reader-status-line = שורת מצב
reader-book-style = הסגנון של הספר
reader-book-fonts = הגופנים של הספר
reader-split-words = פיצול מילים ארוכות
reader-on = פועל
reader-off = כבוי
reader-fonts-title = גופן
reader-font-default = { $font } (הרגיל)
reader-previous = הקודם
reader-next = הבא
reader-part-of = { $part } מתוך { $parts }
reader-no-contents = לספר הזה אין תוכן עניינים.
reader-search-hint = מילים לחיפוש
reader-searching = מחפש…
reader-found = { $places ->
    [0] לא נמצא בספר הזה.
    [one] מקום אחד ב{ $chapters ->
        [one]פרק אחד
       *[other]־{ $chapters } פרקים
    }
   *[other] { $places } מקומות ב{ $chapters ->
        [one]פרק אחד
       *[other]־{ $chapters } פרקים
    }
}
reader-found-most = מוצגים רק { $most } המקומות הראשונים.
reader-go-page = דף
reader-go-percent = אחוז
reader-go-of = מתוך { $pages }
reader-go-percent-sign = %
reader-go = מעבר
reader-go-delete = מחיקת ספרה
reader-go-back = חזרה למקום שבו הייתי
reader-go-start = תחילת הספר
reader-go-last-read = הדף האחרון שנקרא
reader-page-n = דף { $page }
reader-while-reading = בזמן קריאה
reader-sync = סנכרון המקום שלי
reader-sync-about = שומר את המקום בכל ספר בשרת סנכרון משלך, שמדבר KOReader Sync או CrossPoint Sync, כדי להמשיך לקרוא במכשיר אחר. אותו חשבון עובד גם ב־KOReader.
reader-sync-address = כתובת השרת
reader-sync-user = שם משתמש
reader-sync-password = סיסמה
reader-sign-in = כניסה
reader-sync-create = יצירת חשבון
reader-sign-out = יציאה
reader-sync-now = סנכרון עכשיו
reader-sync-checking = בודק מול השרת…
reader-sync-signed-in = מחובר. המקום נשלח תוך כדי קריאה ונטען כשספר נפתח.
reader-sync-fill-in = יש למלא כתובת שרת, שם משתמש וסיסמה.
reader-sync-offline = לא ניתן היה להגיע לשרת. כדאי לבדוק את ה־Wi-Fi ואת כתובת השרת.
reader-sync-wrong = שם המשתמש או הסיסמה שגויים.
reader-sync-taken = שם המשתמש הזה תפוס. אפשר לבחור שם אחר או להיכנס.
reader-sync-server-error = השרת ענה בשגיאה ({ $code }).
reader-sync-bad-server = יש להזין כתובת שרת שמתחילה ב־https://‎ או http://‎.
reader-sync-every = סנכרון מעצמו
reader-sync-every-never = אף פעם
reader-sync-every-minutes = כל { $minutes } דק׳
reader-sync-every-hour = כל שעה
reader-sync-on-sleep = סנכרון לפני שינה
reader-password-show = הצגת הסיסמה
reader-password-hide = הסתרת הסיסמה
reader-sync-offer = היית בעמוד { $page } במכשיר { $device }.
reader-sync-go = מעבר לשם
reader-sync-stay = להישאר כאן

reader-notes = הערות
reader-bookmark = סימון העמוד
reader-bookmark-remove = הסרת הסימנייה
reader-notes-title = הערות וסימניות
reader-notes-all = הכול
reader-notes-highlights = הדגשות
reader-notes-bookmarks = סימניות
reader-notes-none = אין עדיין הערות או סימניות. כדי להדגיש מילה, יש ללחוץ עליה לחיצה ארוכה. כדי לסמן עמוד, יש ללחוץ על הסימנייה בראש התפריט.
reader-mark-highlight = הדגשה, { $chapter }
reader-mark-highlight-plain = הדגשה
reader-mark-bookmark = סימנייה, { $chapter }
reader-mark-bookmark-plain = סימנייה
reader-mark-note = הערה: { $note }
reader-save-notes = שמירת ההערות כקובץ
reader-notes-file = הערות על { $title }
reader-notes-bookmark-word = סימנייה
reader-notes-saved = נשמר בשם { $file } בתיקייה { $folder }.
reader-notes-not-saved = לא ניתן היה לשמור את ההערות כקובץ.
reader-note = הערה
reader-copy = העתקה
reader-more-words = עוד מילים
reader-style-shaded = רקע
reader-style-underline = קו תחתון
reader-style-crossed = קו חוצה
reader-color-yellow = צהוב
reader-color-green = ירוק
reader-color-blue = כחול
reader-color-purple = ורוד
reader-color-gray = אפור
reader-highlight = הדגשה
reader-remove-highlight = הסרת ההדגשה
reader-note-title = הערה
reader-note-save = שמירת ההערה
reader-note-delete = מחיקת ההערה
reader-close = סגירה
reader-note-go = מעבר להערה
reader-link-back = חזרה לעמוד { $page }
reader-link-web = הקישור הזה מוביל אל { $address }, מחוץ לספר.
reader-link-copy = העתקת הכתובת
reader-dict-previous = המילון הקודם
reader-dict-next = המילון הבא
reader-dict-shown-for = מוצג: { $word }
reader-dict-none-installed = עדיין לא הותקן מילון. אפשר להוסיף מילון בהגדרות > מילונים.
reader-dict-not-found = המילה { $word } לא נמצאה במילונים שלך.
reader-dictionaries = מילונים
reader-book-dictionaries = מילונים לספר הזה
reader-book-dictionaries-about = חיפוש המילים נעשה לפי הסדר הזה. כדי לחפש קודם במילון מסוים בספר הזה, יש להעלות אותו. בהגדרות > מילונים נמצא הסדר לכל הספרים.
reader-dict-words = { $words } מילים
reader-dict-off = כבוי בהגדרות
reader-dict-up = העברה למעלה
reader-dict-use-kore-ink = שימוש בסדר של כל הספרים
reader-this-book-heading = הספר הזה
reader-status = מצב הספר
reader-status-not-started = טרם התחיל
reader-status-reading = בקריאה
reader-status-paused = מושהה
reader-status-finished = הסתיים
reader-status-did-not-finish = לא הושלם
reader-end-ask = הגעת לסוף של { $title }. לסמן אותו כספר שהסתיים?
reader-end-not-yet = לא עכשיו
reader-end-finished = סימון כהסתיים

# More page row, and the title of its page: the program's version and license.
reader-about = Kore Ink Reader
# About page: the version.
reader-about-version = גרסה { $version }
# About page: the license notice the GNU AGPL asks for.
reader-about-license = ‏Kore Ink Reader היא תוכנה חופשית: מותר לשתף ולשנות אותה לפי הרישיון הציבורי הכללי של GNU Affero, גרסה 3. היא באה בלי אחריות, ככל שהחוק מתיר.
# About page: the parts it is built on.
reader-about-engine = הספרים מוצגים על ידי CREngine, המנוע של KOReader, ברישיון GNU GPL, ותמונות SVG על ידי LunaSVG עם השינויים של KOReader.
# About page: where the license texts are.
reader-about-texts = טקסטי הרישיונות, גם של כל רכיב שמובנה בתוכנה, נמצאים בתיקייה { $folder }.
# About page: where the source code is.
reader-about-source = קוד המקור: { $address }
# About page: the copyright notice.
reader-about-copyright = ‏© 2026 התורמים ל־Kore Ink. ‏CREngine © 1998–2009 ואדים לופטין, התורמים ל־CoolReader ול־KOReader.

reader-plugins = תוספים
reader-plugins-more = עוד
reader-plugin-waiting = ממתין לתשובה מ־{ $plugin }…
reader-plugin-stop = עצירה
reader-plugin-stopped = התוסף { $plugin } הפסיק לפעול. זה לא משפיע על הספר.
reader-plugin-failed = התוסף { $plugin } לא הצליח לבצע את הפעולה.
reader-plugin-offline = התוסף { $plugin } לא הצליח להתחבר. כדאי לבדוק את ה־Wi-Fi.
reader-plugin-empty = אין כאן עדיין כלום.
reader-plugin-send = סיום
reader-plugin-number = יש להקליד מספר בשדה { $field }.
