use ide::Analysis;
use ide_db::SymbolKind;
use rowan::TextRange;
use vfs::FileId;

#[derive(Debug, Clone)]
pub(crate) struct IndexedSymbol {
    pub name: String,
    pub name_lowercase: String,
    pub kind: SymbolKind,
    pub file_id: FileId,
    pub full_range: TextRange,
    pub focus_range: Option<TextRange>,
    pub container_name: Option<String>,
    pub deprecated: bool,
}

/// Build a flat symbol index from all known files.
/// This is meant to run on a background thread using an Analysis snapshot.
pub(crate) fn build_symbol_index(analysis: &Analysis) -> Vec<IndexedSymbol> {
    let Ok(known_files) = analysis.known_files() else {
        return Vec::new();
    };

    let mut results = Vec::new();

    for (file_id, _ext) in known_files {
        let Ok(Some(file_symbols)) = analysis.symbols(file_id) else {
            continue;
        };

        for idx in &file_symbols {
            collect_symbols_recursive(&file_symbols, idx, file_id, None, &mut results);
        }
    }

    results
}

fn collect_symbols_recursive(
    symbols: &ide_db::Symbols,
    idx: &ide_db::SymbolId,
    file_id: FileId,
    container_name: Option<&str>,
    results: &mut Vec<IndexedSymbol>,
) {
    let symbol = &symbols[idx];
    let name = symbol.name().to_string();

    results.push(IndexedSymbol {
        name_lowercase: name.to_lowercase(),
        name,
        kind: symbol.kind(),
        file_id,
        full_range: symbol.full_range(),
        focus_range: symbol.focus_range(),
        container_name: container_name.map(ToString::to_string),
        deprecated: symbol.deprecated(),
    });

    for child_idx in symbol.children() {
        collect_symbols_recursive(symbols, child_idx, file_id, Some(symbol.name()), results);
    }
}
