import unittest
from input_probe import Evidence, EVENT

def event(code, value, kind=1):
    return EVENT.pack(0, 0, kind, code, value)

class Tests(unittest.TestCase):
    def test_complete(self):
        e = Evidence()
        for source, code in [('keyboard', 30), ('tablet', 272)]:
            e.feed(source, event(code, 1)); e.feed(source, event(code, 0))
        self.assertTrue(e.ready)
    def test_release_only(self):
        e = Evidence(); e.feed('keyboard', event(30, 0)); self.assertFalse(e.completed)
    def test_wrong_source(self):
        e = Evidence(); e.feed('tablet', event(30, 1)); e.feed('tablet', event(30, 0)); self.assertFalse(e.completed)
    def test_repeat_and_wrong_type(self):
        e = Evidence(); e.feed('keyboard', event(30, 2)); e.feed('keyboard', event(30, 0)); e.feed('tablet', event(272, 1, 3)); self.assertFalse(e.down or e.completed)
