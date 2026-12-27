// Shapes and numbers copied from the live IND v SL T20I on 27 Dec 2026.
const bat = (name, runs, balls, fours, sixes, out, dismissal = 'not out') => ({ name, runs, balls, fours, sixes, sr: (runs / balls * 100).toFixed(1), out, dismissal });
const bowl = (name, overs, runs, wickets) => ({ name, overs, maidens: 0, runs, wickets, econ: '0' });
const make = (head, overs, total, iyer, tilak, malinga) => ({
  id: 'y0or5wc58928rwz', url: '/cricket/match/india-vs-sri-lanka/', home: 'India', away: 'Sri Lanka', status: 'live', status_text: '1st innings (home)',
  time: '2026-12-27T13:30:00+00:00', competition: 'T20 Series India vs. Sri Lanka', result_text: '', competition_popular: true, home_score_text: head + '/3', away_score_text: '0/0',
  home_innings: [{ runs: head, wickets: 3, overs, super_over: false }], away_innings: [{ runs: 0, wickets: 0, overs: '0', super_over: false }],
  scorecard: { innings: [{ inning: 1, batting_runs: total, extras: 6,
    batting: [bat('Vaibhav Suryavanshi', 66, 25, 5, 7, true, 'c & b Vijayakanth Viyaskanth'), bat('Abhishek Sharma', 6, 4, 0, 1, true, 'c Dasun Shanaka b Tharindu Ratnayake'), bat('Ishan Pranav Kumar Pandey Kishan', 15, 7, 2, 1, true, 'c & b Eshan Malinga'), iyer, tilak],
    bowling: [bowl('Nuwan Thushara', 1, 12, 0), bowl('Chamindu Wickramasinghe', 1, 33, 0), bowl('Tharindu Ratnayake', 2, 20, 1), malinga, bowl('Kongala Liyanage Janith Vimukthi', 1, 17, 0), bowl('Vijayakanth Viyaskanth', 1, 4, 1)] }] }
});
const I = 'Shreyas Santosh Iyer', T = 'Namboori Thakur Tilak Varma';
exports.a = () => make(106, '7', 110, bat(I, 12, 7, 2, 0, false), bat(T, 5, 3, 0, 0, false), bowl('Eshan Malinga', 1.2, 23, 1));
exports.b = () => make(110, '7.3', 112, bat(I, 12, 7, 2, 0, false), bat(T, 7, 5, 0, 0, false), bowl('Eshan Malinga', 1.4, 25, 1));
