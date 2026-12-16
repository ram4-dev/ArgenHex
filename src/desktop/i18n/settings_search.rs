//! Settings search: the sidebar field (Labs › New settings window) and its
//! results. Not yet reviewed by native speakers, like
//! their neighbouring tables.

/// Columns: Polish, Chinese (Simplified), Japanese, German, Spanish, Ukrainian.
#[rustfmt::skip]
pub(super) const TRANSLATIONS: &[(&str, [&str; 6])] = &[
    ("Meetings is off", ["Spotkania są wyłączone", "会议已关闭", "会議はオフです", "Besprechungen sind aus", "Las reuniones están desactivadas", "Зустрічі вимкнено"]),
    ("Annotate is off", ["Adnotacje są wyłączone", "Annotate 已关闭", "Annotate はオフです", "Annotate ist aus", "Annotate está desactivado", "Annotate вимкнено"]),
    ("ArgenHex is still saving what you typed. Try again in a moment.", ["ArgenHex wciąż zapisuje to, co wpisano. Spróbuj ponownie za chwilę.", "ArgenHex 仍在保存你输入的内容。请稍后再试。", "ArgenHex はまだ入力内容を保存しています。しばらくしてからもう一度お試しください。", "ArgenHex speichert deine Eingabe noch. Versuche es gleich noch einmal.", "ArgenHex aún está guardando lo que escribiste. Inténtalo de nuevo en un momento.", "ArgenHex ще зберігає введене. Спробуйте ще раз за мить."]),
    ("1 result", ["1 wynik", "1 个结果", "1 件の結果", "1 Ergebnis", "1 resultado", "1 результат"]),
    ("{} results", ["Wyniki: {}", "{} 个结果", "{} 件の結果", "{} Ergebnisse", "{} resultados", "Результатів: {}"]),
    ("Show all {} labs", ["Pokaż wszystkie laboratoria ({})", "显示全部 {} 个实验功能", "ラボをすべて表示（{} 件）", "Alle {} Labs anzeigen", "Mostrar los {} labs", "Показати всі лабораторії ({})"]),
];

pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Meetings is off", "Les réunions sont désactivées"),
    ("Annotate is off", "Annotate est désactivé"),
    (
        "ArgenHex is still saving what you typed. Try again in a moment.",
        "ArgenHex enregistre encore ce que vous avez saisi. Réessayez dans un instant.",
    ),
    ("1 result", "1 résultat"),
    ("{} results", "{} résultats"),
    ("Show all {} labs", "Afficher les {} Labs"),
];

pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Meetings is off", "As reuniões estão desativadas"),
    ("Annotate is off", "O Annotate está desativado"),
    (
        "ArgenHex is still saving what you typed. Try again in a moment.",
        "O ArgenHex ainda está salvando o que você digitou. Tente de novo em instantes.",
    ),
    ("1 result", "1 resultado"),
    ("{} results", "{} resultados"),
    ("Show all {} labs", "Mostrar todos os {} Labs"),
];

pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Meetings is off", "Встречи выключены"),
    ("Annotate is off", "Annotate выключен"),
    (
        "ArgenHex is still saving what you typed. Try again in a moment.",
        "ArgenHex всё ещё сохраняет введённое. Повторите попытку через мгновение.",
    ),
    ("1 result", "1 результат"),
    ("{} results", "Результатов: {}"),
    ("Show all {} labs", "Показать все лаборатории ({})"),
];

pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Meetings is off", "A megbeszélések ki vannak kapcsolva"),
    ("Annotate is off", "Az Annotálás ki van kapcsolva"),
    (
        "ArgenHex is still saving what you typed. Try again in a moment.",
        "A ArgenHex még menti a beírt szöveget. Próbálja újra egy pillanat múlva.",
    ),
    ("1 result", "1 találat"),
    ("{} results", "{} találat"),
    ("Show all {} labs", "Összes {} Labor megjelenítése"),
];

pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Meetings is off", "Toplantılar kapalı"),
    ("Annotate is off", "Annotate kapalı"),
    (
        "ArgenHex is still saving what you typed. Try again in a moment.",
        "ArgenHex yazdıklarınızı hâlâ kaydediyor. Birazdan tekrar deneyin.",
    ),
    ("1 result", "1 sonuç"),
    ("{} results", "{} sonuç"),
    ("Show all {} labs", "Tüm {} labı göster"),
];
