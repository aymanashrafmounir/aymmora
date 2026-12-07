use crate::albumaty::{
    CollectionKind, collection_artwork, collection_page, song_artwork, track_page, valid_id,
};
use crate::{problem, upstream_requests};
use worker::{Response, Result};

pub(super) async fn handle(path: &str) -> Result<Response> {
    if valid_id(path) {
        let response = match track_page(path).await {
            Ok(Some(page)) => {
                artwork_response(song_artwork(&page), "Artwork unavailable for this track")
            }
            Ok(None) => problem(404, "Albumaty track not found"),
            Err(()) => problem(502, "The Albumaty track page is temporarily unavailable"),
        }?;
        return upstream_requests(response, 1);
    }

    let collection = path.split_once('/').and_then(|(kind, id)| {
        CollectionKind::from_segment(kind)
            .filter(|_| valid_id(id))
            .map(|kind| (kind, id))
    });
    let Some((kind, id)) = collection else {
        return problem(404, "Endpoint not found");
    };
    let response = match collection_page(id, kind).await {
        Ok(Some(page)) => artwork_response(
            collection_artwork(&page, kind),
            "Artwork unavailable for this collection",
        ),
        Ok(None) => problem(404, "Albumaty collection not found"),
        Err(()) => problem(
            502,
            "The Albumaty collection page is temporarily unavailable",
        ),
    }?;
    upstream_requests(response, 1)
}

fn artwork_response(artwork: Option<String>, unavailable: &str) -> Result<Response> {
    let Some(location) = artwork else {
        return problem(404, unavailable);
    };
    let mut redirect = Response::empty()?.with_status(302);
    redirect.headers_mut().set("Location", &location)?;
    Ok(redirect)
}
