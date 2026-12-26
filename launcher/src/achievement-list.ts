/** The game's own list, in its order: the title reports each by its number, counted from 1. Names are the
 * original ones in every language. Checked against a save: every number that comes with progress is one of
 * those that count something, and its percentage is one that count can have. */
export interface AchievementInfo {
  name: string
  score: number
  /** Kept secret by the game until it is unlocked. */
  hidden: boolean
  about: string
  pl: string
}

const list: [name: string, score: number, hidden: 0 | 1, about: string, pl: string][] = [
  ["Just Like Paradise", 5, 1, "Complete Gone Fishing.", "Ukończ misję Gone Fishing."],
  ["Paradise Lost", 20, 1, "Complete Chapter 1.", "Ukończ rozdział 1."],
  ["T**s Ass Drug Money", 20, 1, "Complete Chapter 2.", "Ukończ rozdział 2."],
  ["Vice City, Baby!", 20, 1, "Complete Chapter 3.", "Ukończ rozdział 3."],
  ["Top Of The World, Ma", 20, 1, "Complete Chapter 4.", "Ukończ rozdział 4."],
  ["You Gotta Know When to Get Off", 50, 1, "Complete the final mission.", "Ukończ ostatnią misję."],
  ["Trust", 10, 1, "Complete Breakfast Run.", "Ukończ misję Breakfast Run."],
  ["Break the Bank", 25, 1, "Complete The Cartel Heist.", "Ukończ misję The Cartel Heist."],
  ["Family Matters", 15, 1, "Complete Child's Play.", "Ukończ misję Child's Play."],
  ["DWNFALL", 15, 1, "Complete Headliners.", "Ukończ misję Headliners."],
  ["Hi-Jacked", 25, 1, "Complete VCIA Takedown.", "Ukończ misję VCIA Takedown."],
  ["Snow Storm", 25, 1, "Complete Operation Savage Glory.", "Ukończ misję Operation Savage Glory."],
  ["A Long Road", 100, 0, "Reach 100% completion.", "Ukończ grę w 100%."],
  ["Cunning Stunts", 40, 0, "Complete 250 stunts.", "Wykonaj 250 wyczynów kaskaderskich."],
  ["Master of None", 20, 0, "Try each type of activity once.", "Spróbuj raz każdego rodzaju aktywności."],
  ["The Shootist", 40, 0, "Earn gold in every Shooting Range challenge.", "Zdobądź złoto we wszystkich wyzwaniach na strzelnicach."],
  ["Top Fun", 15, 0, "Win a Top Fun drone race at every location.", "Wygraj wyścig dronów Top Fun w każdym miejscu."],
  ["Earn Cash, Not Kudos", 20, 0, "Win 20 different races.", "Wygraj 20 różnych wyścigów."],
  ["Baited My Tackle", 10, 0, "Beat Cal in a fishing challenge.", "Pokonaj Cala w zawodach wędkarskich."],
  ["Stick Fiddler", 10, 0, "Complete an arcade game.", "Ukończ grę na automacie."],
  ["Road to Rehabilitation", 15, 1, "Complete the final mission for Andy.", "Ukończ ostatnią misję dla Andy'ego."],
  ["This Was No Boat Accident", 15, 1, "Complete the final mission for Kenton.", "Ukończ ostatnią misję dla Kentona."],
  ["The Lone Rider", 15, 1, "Complete the final mission for Billy.", "Ukończ ostatnią misję dla Billy'ego."],
  ["Strangers & Freaks", 30, 0, "Complete 8 strangers' mission strands.", "Ukończ 8 wątków misji dla nieznajomych."],
  ["Supply & Demand", 20, 1, "Complete the final mission for Randy.", "Ukończ ostatnią misję dla Randy'ego."],
  ["Spin On This!", 15, 1, "Complete the final mission for Tyrone.", "Ukończ ostatnią misję dla Tyrone'a."],
  ["Positive Mental Attitude", 10, 0, "Meditate at every spot across Leonida.", "Medytuj w każdym miejscu do medytacji w Leonidzie."],
  ["Fair Game", 15, 1, "Hunt a unique animal for Bret.", "Upoluj wyjątkowe zwierzę dla Breta."],
  ["Don't Touch My Deck", 30, 0, "Complete 3 collectible card sets.", "Skompletuj 3 zestawy kart kolekcjonerskich."],
  ["You WAiNKer!", 30, 0, "WAiNK It at 100 locations.", "Użyj WAiNK It w 100 miejscach."],
  ["One Last Thing", 5, 0, "Complete 50 challenges.", "Ukończ 50 wyzwań."],
  ["Hot Together", 20, 0, "Lose a 4-star wanted level with your partner.", "Zgub pościg z 4 gwiazdkami razem z partnerem."],
  ["Retail Therapy", 20, 0, "Rob 3 shops in a row with your partner while wanted.", "Obrabuj z partnerem 3 sklepy pod rząd, nie gubiąc pościgu."],
  ["Whip It Good", 20, 0, "Discover 100 vehicles.", "Odkryj 100 pojazdów."],
  ["Gunslinger", 10, 0, "Take down 5 enemies in one use of Combat Focus.", "Pokonaj 5 wrogów podczas jednego skupienia w walce."],
  ["Catch Me If You Can", 10, 1, "Make an unscheduled departure at VCIA.", "Odleć z VCIA poza rozkładem."],
  ["Challenging Tank", 10, 1, "Kinda hot in these Rhinos.", "Trochę gorąco w tych Rhino."],
  ["Sneakthief", 10, 0, "Rob a jewelry store without being detected.", "Obrabuj jubilera i nie daj się wykryć."],
  ["Maximum Withdrawal", 40, 0, "Rob 5 bank vaults and escape.", "Obrabuj 5 skarbców bankowych i ucieknij."],
  ["A Classic Blitz Play", 10, 0, "Rob an armored truck and escape.", "Obrabuj opancerzoną furgonetkę i ucieknij."],
  ["The Goodtime State", 20, 0, "Explore all of Leonida.", "Odkryj całą Leonidę."],
  ["Pest Control", 20, 0, "Rob an illegal operation of each gang.", "Obrabuj nielegalny interes każdego gangu."],
  ["In the Beginning...", 5, 1, "Enjoy a cocktail with a view on Ocean Beach.", "Wypij koktajl z widokiem na Ocean Beach."],
  ["Capital Offense", 5, 1, "Smash out of a vehicle showroom in classic style.", "Wyjedź z salonu samochodowego przez szybę, w klasycznym stylu."],
  ["Let's Go Bowling", 5, 1, "Follow through at the Kolt & Associates' bowling alley.", "Dokończ rzut w kręgielni Kolt & Associates."],
  ["Personal Best", 5, 1, "A partnership with mass appeal.", "Współpraca, która podoba się tłumom."],
  ["Actions Speak Louder", 5, 1, "Choices made, for better or worse.", "Podjęte wybory, na dobre i na złe."],
  ["Bad Luck, I Guess", 5, 1, "Second time's the charm.", "Do dwóch razy sztuka."],
  ["The Truth Is Out There", 5, 1, "What just happened?", "Co się właśnie stało?"],
  ["Ten Pin", 5, 1, "Bowl them over with a melee drive-by.", "Przewróć ich ciosem z jadącego pojazdu."],
  ["Dime on the Dollar", 20, 0, "Launder $250,000 of marked bills through your contacts.", "Wypierz przez swoje kontakty 250 000 $ znaczonych pieniędzy."],
  ["Treat Yo Self", 15, 0, "Spend $100,000 across all shops.", "Wydaj w sklepach 100 000 $."],
  ["Little Boxes", 15, 0, "Purchase all garages.", "Kup wszystkie garaże."],
  ["On the Spot", 15, 0, "Register 10 vehicles in the Scooter Bros app.", "Zarejestruj 10 pojazdów w aplikacji Scooter Bros."],
  ["Vice Got a Price!", 0, 0, "Unlock every other achievement.", "Zdobądź wszystkie pozostałe osiągnięcia."],
]

export const ACHIEVEMENTS: ReadonlyMap<string, AchievementInfo> =
  new Map(list.map(([name, score, hidden, about, pl], i) => [String(i + 1), { name, score, hidden: !!hidden, about, pl }]))
