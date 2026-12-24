mod adaptador;

use wasm_bindgen::prelude::*;

#[wasm_bindgen(typescript_custom_section)]
const TIPOS: &str = r#"
export type Numero = number | string;
export type Decimal = string;

export interface ErrorCalculadora {
  codigo: string;
  mensaje: string;
}

export interface Paso {
  concepto: string;
  formula: string;
  valor: Decimal;
  unidad: string;
}

export interface ParametroUsado {
  nombre: string;
  valor: Decimal;
  unidad: string;
  norma: string;
  fuente_url: string;
  vigente_desde: string | null;
  vigente_hasta: string | null;
}

export interface Desglose {
  pasos: Paso[];
  parametros_usados: ParametroUsado[];
  supuestos: string[];
}

export interface EntradaValidarRut {
  rut: string;
}

export interface EntradaDiaHabil {
  fecha: string;
  calendario?: string;
}

export interface EntradaSumarDiasHabiles {
  fecha: string;
  dias: number;
  calendario?: string;
}

export interface EntradaHonorarios {
  monto: Numero;
  tipo_monto: "bruto" | "liquido";
  fecha_emision: string;
}

export interface EntradaHoraExtra {
  sueldo_mensual: Numero;
  jornada_semanal: Numero;
  horas_extra: Numero;
  fecha: string;
  recargo?: Numero;
}

export interface EntradaReajusteIpc {
  monto: Numero;
  mes_inicial: string;
  mes_final: string;
  indice_inicial: Numero;
  indice_final: Numero;
}

export interface EntradaGratificacion {
  remuneracion_mensual?: Numero;
  fecha?: string;
  remuneraciones_anuales?: Numero;
  anio?: number;
}

export interface RespuestaHonorarios {
  fecha_emision: string;
  tipo_monto: "bruto" | "liquido";
  bruto: Decimal;
  retencion: Decimal;
  liquido: Decimal;
  tasa: Decimal;
  desglose: Desglose;
  fuente: string;
  consultado_en: string;
  limitaciones: string;
}

export interface RespuestaHoraExtra {
  fecha: string;
  jornada_semanal: Decimal;
  horas_extra: Decimal;
  recargo: Decimal;
  valor_hora_ordinaria: Decimal;
  valor_hora_extra: Decimal;
  total: Decimal;
  desglose: Desglose;
  fuente: string;
  consultado_en: string;
  limitaciones: string;
}

export interface RespuestaReajusteIpc {
  monto: Decimal;
  mes_inicial: string;
  mes_final: string;
  monto_reajustado: Decimal;
  diferencia: Decimal;
  variacion_porcentual: Decimal;
  indice_inicial: Decimal;
  indice_final: Decimal;
  desglose: Desglose;
  fuente: string;
  consultado_en: string;
  dato_en: string;
  dato_en_cache: boolean;
  aviso: string | null;
  limitaciones: string;
}

export interface RespuestaGratificacion {
  modalidad: "anual" | "mensual_referencia";
  oficial: boolean;
  base: Decimal;
  porcentaje: Decimal;
  ingreso_minimo: Decimal;
  fecha_ingreso_minimo: string;
  tope: Decimal;
  tope_aplicado: boolean;
  gratificacion: Decimal;
  desglose: Desglose;
  fuente: string;
  consultado_en: string;
  limitaciones: string;
}

export type RespuestaConsulta = { limitaciones: string; [campo: string]: unknown };
"#;

#[wasm_bindgen(js_name = validar_rut)]
pub fn validar_rut(entrada: &str, ahora: &str) -> String {
    adaptador::validar_rut(entrada, ahora)
}

#[wasm_bindgen(js_name = es_dia_habil)]
pub fn es_dia_habil(entrada: &str, ahora: &str) -> String {
    adaptador::es_dia_habil(entrada, ahora)
}

#[wasm_bindgen(js_name = sumar_dias_habiles)]
pub fn sumar_dias_habiles(entrada: &str, ahora: &str) -> String {
    adaptador::sumar_dias_habiles(entrada, ahora)
}

#[wasm_bindgen(js_name = calcular_honorarios)]
pub fn calcular_honorarios(entrada: &str, ahora: &str) -> String {
    adaptador::calcular_honorarios(entrada, ahora)
}

#[wasm_bindgen(js_name = calcular_hora_extra)]
pub fn calcular_hora_extra(entrada: &str, ahora: &str) -> String {
    adaptador::calcular_hora_extra(entrada, ahora)
}

#[wasm_bindgen(js_name = reajustar_por_ipc)]
pub fn reajustar_por_ipc(entrada: &str, ahora: &str) -> String {
    adaptador::reajustar_por_ipc(entrada, ahora)
}

#[wasm_bindgen(js_name = calcular_gratificacion)]
pub fn calcular_gratificacion(entrada: &str, ahora: &str) -> String {
    adaptador::calcular_gratificacion(entrada, ahora)
}
