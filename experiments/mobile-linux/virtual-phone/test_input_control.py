import unittest
from input_control import plan


class InputTests(unittest.TestCase):
    def test_tap(self):
        batches = plan('tap', ['0', '32767'])
        self.assertEqual(batches[0][1]['data']['value'], 32767)
        self.assertTrue(batches[1][0]['data']['down'])
        self.assertFalse(batches[2][0]['data']['down'])

    def test_swipe(self):
        batches = plan('swipe', ['100', '200', '0', '32767'])
        self.assertEqual(len(batches), 13)
        self.assertEqual(batches[-2][1]['data']['value'], 32767)
        self.assertFalse(batches[-1][0]['data']['down'])

    def test_key(self):
        batches = plan('key', ['ret'])
        self.assertTrue(batches[0][0]['data']['down'])
        self.assertFalse(batches[1][0]['data']['down'])

    def test_invalid(self):
        for action, values in [('tap', ['-1', '0']), ('swipe', ['0', '0', '32768', '0']), ('key', ['bad']), ('tap', ['0'])]:
            with self.subTest(action=action, values=values), self.assertRaises(ValueError):
                plan(action, values)


if __name__ == '__main__':
    unittest.main()
