# Tic Tac Toe poker rules

## Deal and reveals

Each table has six seats and uses a fresh standard 52-card deck for each hand. Each seat starts with 100 BB, or 10,000 chips, and posts a 2 BB ante into the pot. There are no blind posts and no preflop betting. Deal four private cards per seat, one card at a time clockwise from the button. There are no burn cards.

The grid uses zero-based, row-major indices.

```text
0 1 2
3 4 5
6 7 8
```

| Street | Reveal order |
|---|---|
| Flop | `[1, 3, 5, 7]` |
| Turn | `[0, 2, 6, 8]` |
| River | `[4]` |

Bet after each reveal. The first eligible seat clockwise from the button starts each round. Rotate the button after every hand.

## Betting

The minimum full opening bet is 100 chips. Bet-to and raise-to amounts describe the total a player will have committed on the current street. A bet to 400 followed by a raise to 900 is a 500-chip raise. The next full raise must go to at least 1,400.

A player with too few chips to match a bet can call for the remainder of their stack. All-in may also be used to put in a short opening bet or short raise. Short all-ins do not change the minimum full raise increment. If a player last called 200 and the full raise increment is 200, a move to 399 does not reopen their raise, while a move to 400 does. A player who checked before the first wager retains the right to raise that wager.

When only one player remains, award the pot immediately. When only one remaining player has chips, they must still respond to any outstanding bet. After that response, reveal any remaining streets and settle the pots if more than one player remains.

## Showdown and pots

Score each player's best standard high hand using exactly two private cards and exactly three board cards from one full row, column, or diagonal. The evaluator compares all 48 combinations. Return uncalled chips before settlement. Folded chips stay in the pot, and folded players cannot win. Each side pot considers only its own eligible players. Split ties evenly and distribute odd chips clockwise from the button.

## Table rotation and scoring

Each table plays 1,000 hands with the same six entrants. Bots can retain memory for the entire block. The starting button advances by one seat per block and per table index, then rotates each hand. The active field then receives a fresh seeded shuffle of opponents and seats. With a single table, the six entrants are reseated. Stacks reset before every hand regardless of the previous hand's outcome.

When the roster size is not divisible by six, some entrants sit out each block. Let `N` be the number of entrants and `r = N mod 6`. For `r > 0`, select `r` consecutive entrants from a seeded circular roster for each block and advance the selection by `r`. A cycle takes `N / gcd(N, r)` blocks. Run complete cycles so all entrants play the same number of hands. The official run ends at the first complete cycle that reaches at least two million table hands. With seven entrants, each plays six of seven blocks, or 6,000 hands.

Net chips for a hand are the final stack minus 10,000, which includes the ante in the result. Sum these deltas across hands. Compute `BB/100 = 100 × net chips ÷ (100 × hands played)`. A bye contributes neither chips nor hands. Compare the exact scores before rounding for display.
