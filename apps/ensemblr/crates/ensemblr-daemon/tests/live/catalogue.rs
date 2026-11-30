use ensemblr_client::Client;
use ensemblr_core::HarnessId;

/// The model the catalogue marks as `harness`'s default, else its first.
pub(crate) async fn default_model(client: &Client, harness: HarnessId) -> String {
    let catalogue = client.list_models().await.unwrap();
    let models: Vec<_> = catalogue
        .groups
        .into_iter()
        .flat_map(|group| group.models)
        .filter(|entry| entry.harness == harness)
        .collect();
    let entry = models
        .iter()
        .find(|entry| entry.is_default)
        .or_else(|| models.first())
        .expect("a model of the Harness in the catalogue");
    entry.id.clone()
}
