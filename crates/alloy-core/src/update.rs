//! Atualização pelo próprio aplicativo (REF-089).

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum UpdatePhase {
    /// Esta instalação não se atualiza sozinha: pacote do sistema ou build
    /// local.
    #[default]
    Unavailable,
    /// Nada mais novo na última conferência, ou nenhuma conferência ainda.
    Current,
    Checking,
    Downloading,
    /// Baixada, conferida e pronta para a troca.
    Ready,
    /// A troca começou: o Alloy vai fechar e abrir de novo.
    Applying,
    /// A última conferência ou o último download não terminou.
    Failed,
    /// A versão nova não abriu e a anterior voltou.
    Reverted,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub phase: UpdatePhase,
    /// Versão em execução.
    pub current: String,
    /// Versão nova, quando há uma.
    pub version: Option<String>,
    /// Novidades, uma por item, nos dois idiomas.
    pub notes: Vec<String>,
    pub notes_en: Vec<String>,
    /// Porcentagem do download, quando o tamanho é conhecido.
    pub progress: Option<u8>,
    /// Última conferência concluída, em segundos desde 1970.
    #[ts(type = "number | null")]
    pub checked_at: Option<u64>,
    /// A versão nova muda o acesso aos aparelhos: o sistema pede a senha.
    pub needs_password: bool,
    /// Confere e baixa sem ninguém pedir.
    pub automatic: bool,
}
