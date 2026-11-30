//! MOD の更新の確認（config-change 3.2）
use es_api::admin::OutdatedItem;
use es_core::{ModSource, query_loaders};

use crate::App;
use crate::error::{Error, Result};

impl<S: ModSource + 'static> App<S> {
    /// 最新のリビジョンの Modrinth の MOD について、互換性のある新しい版を探す
    pub async fn outdated(&self, id: &str) -> Result<Vec<OutdatedItem>> {
        let detail = self.detail(id).await?;
        let target = detail.summary.target.clone();
        let loaders = query_loaders(target.loader, &target.mc_version);
        let mut out = Vec::new();
        for i in &detail.items {
            let (Some(project), Some(mi)) = (i.item_id.modrinth_project(), &i.mod_info) else {
                continue;
            };
            let versions = self
                .source
                .versions(project, &loaders, &target.mc_version)
                .await
                .map_err(|e| Error::new(502, "source_unavailable", e.to_string()))?;
            let compatible = versions
                .into_iter()
                .filter(|v| {
                    v.loaders.iter().any(|l| loaders.contains(&l.as_str()))
                        && v.game_versions.contains(&target.mc_version)
                })
                .collect();
            if let Some(best) = es_resolver::pick_version(compatible)
                && Some(&best.id) != mi.version.modrinth_version_id.as_ref()
            {
                out.push(OutdatedItem {
                    item_id: i.item_id.clone(),
                    title: i.title.clone(),
                    from: mi.version.version_number.clone(),
                    to: best.version_number,
                });
            }
        }
        out.sort_by(|a, b| a.title.cmp(&b.title));
        Ok(out)
    }
}
