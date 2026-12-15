use gentle_core::transcript::{
    Block, CodeCard, Item, adjacent_code_card, code_cards, item_code_cards, last_code_card,
};

fn answer(blocks: &[&str], streaming: bool) -> Item {
    Item::Assistant {
        blocks: blocks.iter().map(|t| Block::Text(t.to_string())).collect(),
        streaming,
        error: None,
    }
}

fn user(text: &str) -> Item {
    Item::User {
        text: text.to_string(),
        images: Vec::new(),
    }
}

/// Each card's fenced source, as the view slices it.
fn sources<'a>(items: &'a [Item], cards: &[CodeCard]) -> Vec<&'a str> {
    cards
        .iter()
        .map(|card| {
            let (ix, block, _) = card.key;
            let Item::Assistant { blocks, .. } = &items[ix] else {
                panic!("a card outside an answer");
            };
            let Block::Text(text) = &blocks[block] else {
                panic!("a card outside a text block");
            };
            &text[card.range.clone()]
        })
        .collect()
}

#[test]
fn cards_follow_reading_order_across_items_and_blocks() {
    let items = vec![
        user("```sh\nnot a card\n```"),
        answer(
            &["intro\n\n```sh\nls\n```\n\nmid\n\n```rust\nfn a() {}\n```"],
            false,
        ),
        answer(&["no code here", "```\nplain\n```"], false),
    ];
    let cards = code_cards(&items);
    assert_eq!(
        cards.iter().map(|c| c.key).collect::<Vec<_>>(),
        vec![(1, 0, 7), (1, 0, 26), (2, 1, 0)]
    );
    assert_eq!(
        sources(&items, &cards),
        vec![
            "```sh\nls\n```",
            "```rust\nfn a() {}\n```",
            "```\nplain\n```"
        ]
    );
}

#[test]
fn streaming_and_mermaid_answers_show_no_cards() {
    let items = vec![
        answer(&["```sh\nstill typing\n```"], true),
        answer(&["```mermaid\ngraph TD\n```\n\n```sh\nls\n```"], false),
        answer(&["~~~mermaid\ngraph TD\n~~~"], false),
    ];
    assert!(code_cards(&items).is_empty());
}

#[test]
fn one_item_lists_only_its_own_cards() {
    let item = answer(&["```sh\nls\n```", "text\n\n```sh\npwd\n```"], false);
    let keys: Vec<_> = item_code_cards(4, &item).iter().map(|c| c.key).collect();
    assert_eq!(keys, vec![(4, 0, 0), (4, 1, 6)]);
    assert!(item_code_cards(0, &user("```sh\nls\n```")).is_empty());
}

#[test]
fn browsing_starts_at_the_newest_card_and_stops_at_the_ends() {
    let items = vec![
        answer(&["```sh\na\n```\n\n```sh\nb\n```"], false),
        user("between"),
        answer(&["none"], false),
        answer(&["```sh\nc\n```"], false),
    ];
    let key = |card: Option<CodeCard>| card.map(|c| c.key);
    assert_eq!(key(last_code_card(&items)), Some((3, 0, 0)));
    // Back through the conversation, across items without cards.
    assert_eq!(
        key(adjacent_code_card(&items, (3, 0, 0), false)),
        Some((0, 0, 13))
    );
    assert_eq!(
        key(adjacent_code_card(&items, (0, 0, 13), false)),
        Some((0, 0, 0))
    );
    assert_eq!(key(adjacent_code_card(&items, (0, 0, 0), false)), None);
    // And forward again.
    assert_eq!(
        key(adjacent_code_card(&items, (0, 0, 0), true)),
        Some((0, 0, 13))
    );
    assert_eq!(
        key(adjacent_code_card(&items, (0, 0, 13), true)),
        Some((3, 0, 0))
    );
    assert_eq!(key(adjacent_code_card(&items, (3, 0, 0), true)), None);
    assert_eq!(key(last_code_card(&[user("hi")])), None);
}

#[test]
fn nested_code_is_not_a_card() {
    let items = vec![answer(&["- item\n\n  ```sh\n  nested\n  ```\n"], false)];
    assert!(code_cards(&items).is_empty());
}
