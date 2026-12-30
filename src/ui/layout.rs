//! <L> <C> <R> e a montagem de cada linha da lista.

use crate::util::fit;

use super::tags::{RowValues, count_tag, row_tag};

/// Separa o formato em (esquerda, centro, direita). As marcas são opcionais, mas
/// têm que seguir a ordem `<L>` `<C>` `<R>`: não dá para voltar.
pub(super) fn split_alignment(fmt: &str) -> Result<[String; 3], &'static str> {
    const MARKERS: [&str; 3] = ["<L>", "<C>", "<R>"];
    let mut parts: [String; 3] = Default::default();
    let mut current = 0;
    let mut rest = fmt;
    loop {
        let next = MARKERS
            .iter()
            .enumerate()
            .filter_map(|(order, m)| rest.find(m).map(|pos| (pos, order)))
            .min();
        let Some((pos, order)) = next else {
            parts[current].push_str(rest);
            return Ok(parts);
        };
        if order < current {
            return Err("[File] format: wrong order, use <L> <C> <R>");
        }
        parts[current].push_str(&rest[..pos]);
        rest = &rest[pos + MARKERS[order].len()..];
        // o espaço logo depois de <C> e <R> não conta para o alinhamento
        if order > 0 {
            rest = rest.trim_start();
        }
        current = order;
    }
}

enum RowSeg<'a> {
    Lit(String),
    /// Valor + largura fixa da coluna (`None` = coluna flexível, usada pelo nome).
    Tag(&'a str, Option<usize>),
    /// `{$Intens + texto}`: valor já montado + largura da coluna.
    Owned(String, usize),
}

/// Monta o miolo da linha com `total` colunas, respeitando `<L>`, `<C>` e `<R>`.
/// Com erro no formato, as marcas são ignoradas (o erro aparece no status).
pub(super) fn render_row(fmt: &str, v: &RowValues, total: usize) -> String {
    let [left, center, right] = split_alignment(fmt).unwrap_or_else(|_| {
        let plain = fmt.replace("<L>", "").replace("<C>", "").replace("<R>", "");
        [plain, String::new(), String::new()]
    });
    // centro e direita usam a largura natural; a esquerda preenche o que sobrar
    let center = render_part(center.trim_end(), v, None);
    let right = render_part(&right, v, None);
    let center_w = center.chars().count();
    let right_start = total.saturating_sub(right.chars().count());
    let center_start = (total.saturating_sub(center_w) / 2).min(right_start.saturating_sub(center_w));
    let limit = if center.is_empty() {
        right_start
    } else {
        center_start
    };

    let mut body = render_part(&left, v, Some(limit));
    if !center.is_empty() {
        body = format!("{body:<center_start$}{center}");
    }
    if !right.is_empty() {
        body = format!("{body:<right_start$}{right}");
    }
    fit(&body, total)
}

/// Monta um trecho: cada tag ocupa uma coluna de largura fixa (alinhada entre as
/// linhas). `{Fname}` tem a largura do maior nome, cortada se passar de `space`.
fn render_part(fmt: &str, v: &RowValues, space: Option<usize>) -> String {
    let mut segs: Vec<RowSeg<'_>> = Vec::new();
    let mut lit = String::new();
    let mut rest = fmt;

    while let Some(open) = rest.find('{') {
        lit.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            // "{" sem fechamento: vira texto normal
            lit.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let name = &after[..close];
        if let Some((text, width)) = count_tag(name, &v.count) {
            if !lit.is_empty() {
                segs.push(RowSeg::Lit(std::mem::take(&mut lit)));
            }
            segs.push(RowSeg::Owned(text, width));
            rest = &after[close + 1..];
            continue;
        }
        match row_tag(name, v) {
            Some((val, width)) => {
                if !lit.is_empty() {
                    segs.push(RowSeg::Lit(std::mem::take(&mut lit)));
                }
                segs.push(RowSeg::Tag(val, width));
            }
            // tag desconhecida: mantém o texto como escrito
            None => {
                lit.push('{');
                lit.push_str(name);
                lit.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    lit.push_str(rest);
    if !lit.is_empty() {
        segs.push(RowSeg::Lit(lit));
    }

    let mut fixed = 0usize;
    let mut flex = 0usize;
    for s in &segs {
        match s {
            RowSeg::Lit(t) => fixed += t.chars().count(),
            RowSeg::Tag(_, Some(w)) => fixed += *w,
            RowSeg::Tag(_, None) => flex += 1,
            RowSeg::Owned(_, w) => fixed += *w,
        }
    }
    let flex_w = space.map(|w| (w.saturating_sub(fixed) / flex.max(1)).max(8));

    let mut body = String::new();
    for s in &segs {
        match s {
            RowSeg::Lit(t) => body.push_str(t),
            RowSeg::Tag(val, Some(w)) => body.push_str(&fit(val, *w)),
            RowSeg::Tag(val, None) => match flex_w {
                Some(w) => body.push_str(&fit(val, w.min(val.chars().count()))),
                None => body.push_str(val),
            },
            RowSeg::Owned(val, w) => body.push_str(&fit(val, *w)),
        }
    }
    body
}
