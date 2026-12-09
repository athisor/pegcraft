//! Rasterizado por GPU (vello sobre wgpu) del contrato `scene_ir`, con el modelo y la validacion de `pegcraft-scene-ir`.

pub mod contexto;
pub mod ir;

pub use contexto::{Blanco, Contexto, Opciones};
pub use ir::{renderizar, renderizar_json, renderizar_json_en, Aviso, Destino, Error, Informe, Politica, Salida};
