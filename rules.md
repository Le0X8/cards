# Rules

## Goal

Get rid of all your hand cards. Whoever manages first finishes in first place, the others play on for the next places. The last player left finishes last.

## Setup

- 2 or more players. You need 1 deck per 2 players (rounded up). A deck has 52 cards in 4 colors (red, yellow, green, blue) with the values 1 to 13, plus 2 jokers.
- One **1** is taken out and laid face up on the table. It's the first stack.
- Everyone gets 8 hand cards. The rest becomes the drawing stack.
- A random player starts, then play goes clockwise.

## What you can see

- Only you see your own hand cards.
- Of the other hands you only see roughly how many cards there are: the exact number below 5, otherwise "5+", "10+", "15+" and so on.
- Of each stack you see the top card, the colors of a few cards below it, and roughly how many cards it has (counted like the hands).

## Your turn

Do one of these:

- **Lay a card** on a stack.
- **Draw a card.** After that you may lay any card or pass.

You may always draw, even if you could lay a card. Your turn is over once you've laid a card. Usually that's one card per turn, the 6, 10 and 13 are exceptions.

## Laying cards

- Lay a card on an open stack whose top card has the **same color or the same value**.
- Some cards change this rule, see below.
- Nothing may be laid on a closed stack.
- At least one stack always stays open.

## The cards

### Joker (X): Wish a color

- Goes on any open stack, even on a 4 or another joker.
- You pick a color: the next card on it must have that color. If the joker was your last card, the color is picked randomly.

### 1: New stack

- Opens a new stack. A 1 can never be laid on another card.

### 2: Close

- Closes the stack it's laid on. Nothing can be laid on it anymore.
- Can't be laid on the last open stack.

### 3: Steal

- The next player takes 1 random card from your hand.
- They can dodge it by laying a 3 on the same stack. Then the player after them takes 2 random cards from them, and so on: every 3 in a row adds one card.
- If someone has fewer cards than have to be taken, all of them are taken.
- After taking, the player still plays their normal turn. A 3 laid then starts a new chain.
- A 3 laid as your last card does nothing.

### 4: Red or yellow

- Only red or yellow cards may be laid directly on a 4, whatever their value. A blue 4 may not go on a green 4.

### 5: Everyone draws

- Everyone draws a card, you too. Players in pre-win don't.
- Since you draw as well, a 5 can't be your last card (unless the drawing stack has no card left to give).

### 6: Run

- Lay lower cards together with the 6, below it: 5-6, 4-5-6, and so on down to 1-2-3-4-5-6.
- The run may not have gaps, colors may be mixed.
- Only the 6 has to fit on the stack. The cards below it have no effects and ignore all rules.

### 7: Instant win

- Laying a 7 on a 6 meets the winning condition right away (see Winning). Any 7 may go on any 6, whatever the color.
- Everywhere else, a 7 is a normal card.

### 8: Exchange

- Swap the 8 with the top card of an open stack: the 8 goes on the stack, the old top card goes into your hand.
- The 8 has to fit on the card it replaces.
- Since you always get a card back, you can't get rid of your last card with an 8.
- Funny trick: swapping with a lone 1 puts the 8 at the bottom, and you get the 1 back to open another stack.

### 9: Rock paper scissors

- Play rock paper scissors against the next player until someone wins. The winner gives the loser 2 hand cards of their choice (all of them if they have fewer).
- After 5 ties in a row, nothing happens.
- This can empty either player's hand. If the 9 was your last card and you lose, you're back in the game with 2 cards.
- The next player has to play even if they're in pre-win (see Winning). If they lose, the cards they get put them back in the game.

### 10: Smuggling

- A 10 can't be laid normally. It can only be smuggled: select one or more 10s together with the card you lay, and they go into the stack right below it.
- The others only see the card you laid, but the 10s show up as colors in the stack below it. Watch closely!
- Until the smuggler's next turn, every player may **report** them. At the start of that turn the reports are checked:
  - Caught: the smuggled 10s that are still in the stack go back to the smuggler, who also draws 1 penalty card per reporter.
  - Not smuggled: every reporter draws 2 penalty cards.
  - The 10s have left their stack in the meantime (e.g. the stack got reshuffled or swapped away): the smuggler got lucky, nobody draws.

### 11: Buuh

- Press **Buuh!** before laying an 11. If you forget, the 11 comes back to your hand, you draw a penalty card and your turn is over.

### 12: Swap

- Pick a stack (open or closed, but not one you used this turn). The next player swaps their whole hand with it: they take the stack's cards, and their old hand becomes the stack, in random order.
- This also hits a next player in pre-win (see Winning): they take the stack's cards and are back in the game. If their hand was empty, the stack is gone.
- The new stack triggers no effects (a 7 landing on a 6 inside it doesn't win). Only its new top card counts:
  - A 2 on top closes it, unless it's the last open stack.
  - Otherwise it's open, even if it was closed before.
  - A 4 on top: only red or yellow cards may go on it.
  - A joker on top gets a random color. A 10 on top counts as a normal card.
- If there's no stack to pick, the 12 does nothing.

### 13: One more

- After a 13 you may lay another card on a stack you haven't used this turn (opening a new stack with a 1 counts). If that's a 13 again, you may lay yet another one, and so on.
- If none of your cards fits anywhere then, your turn ends right away.

## The drawing stack

- When it's empty, all closed stacks are shuffled into a new drawing stack.
- If there are none, a random stack with more than 1 card gives up all its cards except the top one.
- If that's not possible either, nothing is drawn.

## Winning

- You meet the winning condition when your hand is empty (this can also happen on someone else's turn, e.g. through a 3 or rock paper scissors) or when you lay a 7 on a 6.
- You're then in **pre-win** until your next turn, so reports against you can still be checked. In pre-win, 3s and 5s don't hit you and you can't report others. A 9 or 12 still does: if it gives you cards, you're back in the game.
- At your next turn: if you weren't caught smuggling, you've won and leave the game. Cards still in your hand go under the drawing stack. If you were caught, you're back in the game.

## Online play

### Time

- The host picks the time per turn in the lobby: 5, 15, 30, 60, 90 or 120 seconds (15 by default).
- When your time runs out, your turn is skipped and you draw a card. If you already drew or laid a 13, your turn just ends. If a 3 hit you, you take the cards first.
- The time starts again after you draw and after every 13.
- Other choices (joker color, the stack for a 12, rock paper scissors, which cards to give) have 10 seconds. After that, something random is picked.

### Bots, AFK and disconnects

- If you disconnect, a bot plays for you until you're back.
- If you run out of time 3 turns in a row, you're set AFK and the bot plays for you until you turn AFK off. You can also turn AFK on yourself.
- The bot makes random valid moves. It may smuggle, but never reports anyone. Whatever it does counts for you.
- If everyone still in the game is disconnected (or some disconnected and the rest AFK), the game pauses. If nobody comes back within 2 minutes, it ends. If everyone is AFK, the game is cancelled.

### Lobby

- Whoever creates the lobby is the host: they pick the turn time, can kick players and start the game.
- The host can pass the host role on to another player. If the host leaves, the player who joined next becomes the host.
- After a game, the host can start a new one: the lobby opens again with the same code, and everyone who is still there comes along. Everyone else waits for the host on the results screen (or leaves). The host can also end a running game this way.
- A lobby closes after 10 minutes if the game hasn't started.
- Sending an invalid move gets you kicked into last place. The app only offers valid moves, so this only happens to cheaters.
