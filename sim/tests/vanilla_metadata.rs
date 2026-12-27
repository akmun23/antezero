//! Vanilla rule/dump metadata regressions from actual game behavior.
use sim::data::{Back, BlindKind, Edition, HandType, Joker, Planet, Rank, Spectral, Voucher};
use sim::inject::{Consumable, Inject};
use sim::{Action, CardMask, Game, Stake};

fn hand(jokers: &[Joker]) -> Game {
	let mut g = Game::new_run("RULES", Back::Red, Stake::Gold);
	for &j in jokers {
		g.inject(Inject::joker(j));
	}
	g.step(Action::SelectBlind).expect("first blind");
	for c in &mut g.areas.hand.cards {
		c.rank = Rank::Two;
	}
	g.areas.hand.cards[0].rank = Rank::Ace;
	g.blind.chips = 100_000.0;
	g
}

#[test]
fn nonhand_slot_metadata_tracks_vouchers_and_negative_ownership() {
	fn expect(g: &Game, joker: f64, consumable: f64) {
		let l = &g.areas.limits;
		assert_eq!((l.jokers.limit, l.jokers.real), (joker, joker));
		assert_eq!(
			(l.consumables.limit, l.consumables.real),
			(consumable, consumable)
		);
		let restored = Game::from_dump(&g.to_dump()).expect("roundtrip");
		assert_eq!(restored.areas.limits, *l);
	}
	let mut g = Game::new_run("SLOTS", Back::Red, Stake::Gold);
	expect(&g, 5.0, 2.0);
	g.inject(Inject::Voucher(Voucher::CrystalBall));
	expect(&g, 5.0, 3.0);
	g.inject(Inject::Voucher(Voucher::Antimatter));
	expect(&g, 6.0, 3.0);
	g.inject(Inject::Joker {
		joker: Joker::Joker,
		edition: Some(Edition::Negative),
		eternal: false,
	});
	expect(&g, 7.0, 3.0);
	g.inject(Inject::Consumable {
		card: Consumable::Planet(Planet::Pluto),
		edition: Some(Edition::Negative),
	});
	expect(&g, 7.0, 4.0);
	g.step(Action::SelectBlind).expect("first blind");
	g.step(Action::SellJoker(0)).expect("remove negative joker");
	expect(&g, 6.0, 4.0);
	g.step(Action::SellConsumable(0))
		.expect("remove negative consumable");
	expect(&g, 6.0, 3.0);
}

#[test]
fn manual_discard_highlight_updates_only_blind_check_flag() {
	for (blind, expected) in [
		(BlindKind::Plant, false),
		(BlindKind::Psychic, true),
		(BlindKind::Eye, true),
		(BlindKind::Mouth, true),
		(BlindKind::Arm, true),
		(BlindKind::Ox, true),
	] {
		let mut g = hand(&[]);
		g.blind.kind = Some(blind);
		g.blind.triggered = !expected;
		g.blind.eye_hands.insert(HandType::HighCard);
		g.blind.only_hand = Some(HandType::Pair);
		g.round.most_played_hand = HandType::HighCard;
		g.hands[HandType::HighCard].level = 2.;
		let (cash, eye, mouth, level) = (
			g.run.dollars,
			g.blind.eye_hands,
			g.blind.only_hand,
			g.hands[HandType::HighCard].level,
		);
		g.step(Action::Discard(CardMask::first(1)))
			.expect("manual discard");
		assert_eq!(g.blind.triggered, expected, "{blind:?}");
		assert_eq!(g.run.dollars, cash, "discard check never pays Ox");
		assert_eq!(
			g.hands[HandType::HighCard].level,
			level,
			"discard check never levels down Arm"
		);
		assert_eq!(g.blind.eye_hands, eye);
		assert_eq!(g.blind.only_hand, mouth);
	}
}

#[test]
fn spectral_created_card_metadata_and_hologram_growth() {
	for (spectral, n) in [
		(Spectral::Familiar, 3),
		(Spectral::Grim, 2),
		(Spectral::Incantation, 4),
	] {
		let mut g = hand(&[Joker::Hologram]);
		let before = g.areas.playing_card_count();
		let xmult = g.areas.jokers[0].ability.x_mult;
		g.inject(Inject::Consumable {
			card: Consumable::Spectral(spectral),
			edition: None,
		});
		let prior_id = g.areas.last_id;
		g.step(Action::UseConsumable {
			index: 0,
			targets: CardMask::EMPTY,
		})
		.expect("spectral creates cards");
		let created: Vec<_> = g
			.areas
			.hand
			.cards
			.iter()
			.filter(|c| c.core.id > prior_id)
			.collect();
		assert_eq!(created.len(), n, "{spectral:?}");
		assert!(created.iter().all(|c| !c.core.added_to_deck));
		assert_eq!(g.areas.playing_card_count(), before + n - 1);
		assert_eq!(
			g.areas.jokers[0].ability.x_mult,
			xmult + f64::from(u32::try_from(n).expect("small count")) * 0.25
		);
	}
}
