//! Screen recording transcript lab strings for French, Portuguese, Russian,
//! Hungarian, and Turkish, kept beside the other labs' rows so the main
//! translation files stay under the source cap.

/// French, for the lab's title and summary.
#[rustfmt::skip]
pub(super) const FRENCH: &[(&str, &str)] = &[
    ("Screen recording transcript", "Transcription de l'enregistrement d'écran"),
    ("Transcribe a screen recording's microphone audio as it records, and copy the transcript to the clipboard when it stops", "Transcrivez l'audio du micro d'un enregistrement d'écran pendant qu'il s'enregistre et copiez la transcription dans le presse-papiers à l'arrêt"),
];

/// Brazilian Portuguese, for the lab's title and summary.
#[rustfmt::skip]
pub(super) const PORTUGUESE: &[(&str, &str)] = &[
    ("Screen recording transcript", "Transcrição da gravação de tela"),
    ("Transcribe a screen recording's microphone audio as it records, and copy the transcript to the clipboard when it stops", "Transcreva o áudio do microfone da gravação de tela enquanto ela grava e copie a transcrição para a área de transferência quando parar"),
];

/// Russian, for the lab's title and summary.
#[rustfmt::skip]
pub(super) const RUSSIAN: &[(&str, &str)] = &[
    ("Screen recording transcript", "Расшифровка записи экрана"),
    ("Transcribe a screen recording's microphone audio as it records, and copy the transcript to the clipboard when it stops", "Расшифровывайте звук микрофона записи экрана во время записи и копируйте расшифровку в буфер обмена после остановки"),
];

/// Hungarian, for the lab's title and summary.
#[rustfmt::skip]
pub(super) const HUNGARIAN: &[(&str, &str)] = &[
    ("Screen recording transcript", "Képernyőfelvétel átirata"),
    ("Transcribe a screen recording's microphone audio as it records, and copy the transcript to the clipboard when it stops", "Írja át a képernyőfelvétel mikrofonhangját rögzítés közben, és másolja az átiratot a vágólapra a leállításkor"),
];

/// Turkish, for the lab's title and summary.
#[rustfmt::skip]
pub(super) const TURKISH: &[(&str, &str)] = &[
    ("Screen recording transcript", "Ekran kaydı transkripti"),
    ("Transcribe a screen recording's microphone audio as it records, and copy the transcript to the clipboard when it stops", "Ekran kaydı sürerken mikrofon sesini yazıya dökün ve durduğunda transkripti panoya kopyalayın"),
];
