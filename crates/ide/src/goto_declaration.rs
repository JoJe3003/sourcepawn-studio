use base_db::FilePosition;
use hir::{HasSource, Semantics};
use hir_def::{
    resolver::global_resolver, DefDatabase, FunctionKind,
};
use smol_str::ToSmolStr;
use syntax::utils::ts_range_to_text_range;
use vfs::FileId;

use crate::{
    goto_definition::{find_inner_name_range, NavigationTarget},
    RangeInfo, RootDatabase,
};

/// Navigate to the forward/native declaration of the symbol under cursor.
///
/// For functions that have a `forward` or `native` declaration in an `.inc` file,
/// this returns the declaration location. For all other symbols, this falls back
/// to the definition (declaration == definition).
pub(crate) fn goto_declaration(
    db: &RootDatabase,
    pos: FilePosition,
) -> Option<RangeInfo<Vec<NavigationTarget>>> {
    let sema = &Semantics::new(db);
    let preprocessing_results = sema.preprocess_file(pos.file_id);
    let tree = sema.parse(pos.file_id);
    let root_node = tree.root_node();
    let source = sema.preprocessed_text(pos.file_id);

    let offset: u32 = preprocessing_results
        .source_map()
        .closest_s_position_always(pos.offset)
        .into();

    let node = root_node.descendant_for_byte_range(offset as usize, offset as usize)?;
    let text = node.utf8_text(source.as_ref().as_bytes()).ok()?;

    let ts_range = ts_range_to_text_range(&node.range());
    let u_range = preprocessing_results
        .source_map()
        .closest_u_range_always(ts_range);

    let resolver = global_resolver(db, pos.file_id);
    let value = resolver.resolve_ident(text)?;

    match value {
        hir_def::resolver::ValueNs::FunctionId(ids) => {
            // Filter for Forward/Native declarations
            let declaration_ids: Vec<_> = ids
                .iter()
                .filter(|id| {
                    let data = db.function_data(id.value);
                    matches!(data.kind, FunctionKind::Forward | FunctionKind::Native)
                })
                .collect();

            if !declaration_ids.is_empty() {
                let navs: Vec<NavigationTarget> = declaration_ids
                    .into_iter()
                    .filter_map(|id| {
                        nav_target_for_function(db, sema, id.file_id, id.value)
                    })
                    .collect();

                if !navs.is_empty() {
                    return Some(RangeInfo::new(u_range, navs));
                }
            }

            // No Forward/Native found — fall back to definition (declaration == definition).
            let navs: Vec<NavigationTarget> = ids
                .iter()
                .filter_map(|id| nav_target_for_function(db, sema, id.file_id, id.value))
                .collect();

            if navs.is_empty() {
                None
            } else {
                Some(RangeInfo::new(u_range, navs))
            }
        }
        // For non-function symbols, fall back to goto_definition behavior.
        _ => {
            // Delegate to goto_definition for non-function symbols.
            crate::goto_definition::goto_definition(db, pos)
        }
    }
}

fn nav_target_for_function(
    db: &RootDatabase,
    sema: &Semantics<'_, RootDatabase>,
    file_id: FileId,
    func_id: hir_def::FunctionId,
) -> Option<NavigationTarget> {
    let func = hir::Function::from(func_id);
    let name = func.name(db).to_smolstr();
    let source_tree = sema.parse(file_id);
    let def_node = func.source(db, &source_tree)?.value;
    let name_range = find_inner_name_range(&def_node);
    let target_preprocessing_results = sema.preprocess_file(file_id);

    Some(NavigationTarget {
        name,
        file_id,
        full_range: target_preprocessing_results
            .source_map()
            .closest_u_range_always(ts_range_to_text_range(&def_node.range())),
        focus_range: target_preprocessing_results
            .source_map()
            .closest_u_range_always(name_range)
            .into(),
    })
}
