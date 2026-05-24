/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/



// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"
#include <hintids.hxx>
#include <tools/stream.hxx>
#include <svtools/rtftoken.h>
#include <svtools/rtfkeywd.hxx>
#include <svl/intitem.hxx>
#include <svtools/rtfout.hxx>
#include <editeng/lrspitem.hxx>
#include <editeng/fontitem.hxx>
#include <editeng/fhgtitem.hxx>
#include <editeng/wghtitem.hxx>
#include <editeng/postitem.hxx>
#include <editeng/cmapitem.hxx>
#include <editeng/crsditem.hxx>
#include <editeng/colritem.hxx>
#include <editeng/udlnitem.hxx>
#include <editeng/wrlmitem.hxx>
#include <shellio.hxx>
#include <fltini.hxx>
#include <swtypes.hxx>
#include <swparrtf.hxx>
#include <ndtxt.hxx>
#include <doc.hxx>
#include <docary.hxx>
#include <pam.hxx>
#include <charfmt.hxx>
#include <charatr.hxx>
#include <paratr.hxx>
#ifndef _CMDID_H
#include <cmdid.h>
#endif
#include <numrule.hxx>

#define RTF_NUMRULE_NAME "RTF_Num"

	}

	if( pCurRule && pCurRule->IsContinusNum() )
		lcl_ExpandNumFmts( *pCurRule );

	SkipToken( -1 );		// die schliesende Klammer wird "oben" ausgewertet
}

sal_Bool lcl_IsEqual( SwNumRule* pOrigRule, SwNumRule* pRule )
{
	sal_Bool bRet = 0;
	if( pOrigRule && pRule )
	{
		bRet =  pOrigRule->GetRuleType() == pRule->GetRuleType() &&
				pOrigRule->IsContinusNum() == pRule->IsContinusNum() &&
				pOrigRule->IsAbsSpaces() == pRule->IsAbsSpaces();
		if( bRet )
			for( sal_uInt8 n = 0; bRet && n < MAXLEVEL; ++n )
			{
				const SwNumFmt* pOFmt = pOrigRule->GetNumFmt( n ),
							  *	pFmt = pRule->GetNumFmt( n );
				if( pFmt && pOFmt )
				{
					SwCharFmt* pOCFmt = pOFmt->GetCharFmt(),
							 * pCFmt = pFmt->GetCharFmt();
					if( pOCFmt && pCFmt )
					{
                        bRet = 0 != (pCFmt->GetAttrSet() == pOCFmt->GetAttrSet());
					}
					else
						bRet = !pCFmt && !pOCFmt;
					if( bRet )
					{
						((SwNumFmt*)pOFmt)->SetCharFmt( 0 );
						((SwNumFmt*)pFmt)->SetCharFmt( 0 );
						bRet = *pOFmt == *pFmt;
						((SwNumFmt*)pOFmt)->SetCharFmt( pOCFmt );
						((SwNumFmt*)pFmt)->SetCharFmt( pCFmt );
					}
				}
				else
					bRet = !pFmt && !pOFmt;
			}
	}
	return bRet;
}

void SwRTFParser::ReadListOverrideTable()
{
	int nToken;
	int nNumOpenBrakets = 1;		// die erste wurde schon vorher erkannt !!
	SwListEntry aEntry;
	SwNumRule* pRule = 0, *pOrigRule = 0;
	sal_uInt8 nNumLvl = 0;
	sal_Bool bOverrideFormat = sal_False, bOverrideStart = sal_False;

	while( nNumOpenBrakets && IsParserWorking() )
	{
		switch( ( nToken = GetNextToken() ))
		{
		case '}':
			if( --nNumOpenBrakets && IsParserWorking() )
			{
				// Style konnte vollstaendig gelesen werden,
				// also ist das noch ein stabiler Status
				SaveState( RTF_LISTOVERRIDETABLE );

				if( 1 == nNumOpenBrakets )
				{
					bOverrideFormat = sal_False, bOverrideStart = sal_False;
					if( pRule )
					{
						if( lcl_IsEqual( pOrigRule, pRule ))
						{
							// no changes on the rule -> use the original rule
							aEntry.nListDocPos = pDoc->FindNumRule(
													pOrigRule->GetName() );
							// delete the temp Rule
							RemoveUnusedNumRule( pRule );
						}
						else if( pRule->IsContinusNum() )
							lcl_ExpandNumFmts( *pRule );
					}

					if( aEntry.nListId && aEntry.nListNo )
					{
						int nMatch=-1;
						for( size_t n = aListArr.size(); n; )
						{
							if( aListArr[ --n ].nListId == aEntry.nListId)
							{
								nMatch=n;
								break;
							}
						}
						if(nMatch>=0)
						{
                            sal_uInt16 nMatch2 = static_cast< sal_uInt16 >(nMatch);
                            if (!aListArr[nMatch2].nListNo )
							{
                                aListArr[nMatch2].nListNo = aEntry.nListNo;
							}
							else
							{
                                aEntry.nListDocPos=aListArr[nMatch2].nListDocPos;
                                aEntry.nListTemplateId=aListArr[nMatch2].nListTemplateId;
								aListArr.push_back( aEntry );
							}
							if(pOrigRule)
                                aListArr[nMatch2].nListDocPos = aEntry.nListDocPos;
						}
					}
					aEntry.Clear();
					pOrigRule = 0;
					pRule = 0;
				}
			}
			break;

		case '{':
			{
				if( RTF_IGNOREFLAG != GetNextToken() )
					nToken = SkipToken( -1 );
				// Unknown und alle bekannten nicht ausgewerteten Gruppen
				// sofort ueberspringen
				else if( RTF_UNKNOWNCONTROL != ( nToken = GetNextToken() ))
					nToken = SkipToken( -2 );
				else
				{
					// gleich herausfiltern
					ReadUnknownData();
					nToken = GetNextToken();
					if( '}' != nToken )
						eState = SVPAR_ERROR;
					break;
				}
				++nNumOpenBrakets;
			}
			break;

		case RTF_LISTOVERRIDE:		aEntry.Clear();					break;
		case RTF_LISTID:			aEntry.nListId = nTokenValue;	break;
		case RTF_LS:				aEntry.nListNo = nTokenValue;	break;
		case RTF_LISTOVERRIDECOUNT:
			if( nTokenValue )
			{
				pRule = 0;
				// dann erzeugen wir mal schnell eine Kopie von der NumRule,
				// denn diese wird jetzt mal kurz veraendert.
				if( aEntry.nListId )
					for( size_t n = 0; n < aListArr.size(); ++n )
						if( aListArr[ n ].nListId == aEntry.nListId )
						{
							pRule = pDoc->GetNumRuleTbl()[
												aListArr[ n ].nListDocPos ];
							pOrigRule = pRule;

							String sTmp( String::CreateFromAscii(
								RTL_CONSTASCII_STRINGPARAM( RTF_NUMRULE_NAME " 1" )));
							aEntry.nListDocPos = pDoc->MakeNumRule( sTmp, pRule );
							pRule = pDoc->GetNumRuleTbl()[ aEntry.nListDocPos ];
                            // --> OD 2008-07-08 #i91400#
                            pRule->SetName( pDoc->GetUniqueNumRuleName( &sTmp, sal_False ),
                                            *pDoc );
                            // <--
							pRule->SetAutoRule( sal_False );
							nNumLvl = (sal_uInt8)-1;
							aListArr.push_back( aEntry );
							break;
						}

			}
			break;

		case RTF_LISTLEVEL:
			if( pRule && bOverrideFormat )
			{
				if( ++nNumLvl < MAXLEVEL )
					pRule->Set( nNumLvl, pRule->Get( nNumLvl ));
				ReadListLevel( *pRule, nNumLvl );
			}
			break;

		case RTF_LEVELSTARTAT:
			if( pRule && bOverrideStart )
			{
			}
			break;

		case RTF_LISTOVERRIDESTART:
			bOverrideStart = sal_True;
			break;

		case RTF_LISTOVERRIDEFORMAT:
			bOverrideFormat = sal_True;
			break;

		case RTF_LFOLEVEL:
			// was fehlt noch?
			break;
		}
	}

	// search the outline numrule and set it into the doc
	if( GetStyleTbl().Count() )
	{
		if( !bStyleTabValid )
			MakeStyleTab();

        const SfxPoolItem* pItem( 0 );
        const SwTxtFmtColl* pColl( 0 );
        sal_uInt16 nRulePos( USHRT_MAX );
		const SwNumRule *pNumRule = 0;
        SvxRTFStyleType* pStyle = GetStyleTbl().First();
		do {
            // --> OD 2007-12-17 #151213#
            // suppress deletion of outline list style.
            // refactoring of code: no assignments in if-condition
//            if( MAXLEVEL > pStyle->nOutlineNo &&
//                0 != ( pColl = aTxtCollTbl.Get( (sal_uInt16)GetStyleTbl().
//                                                        GetCurKey() )) &&
//                SFX_ITEM_SET == pColl->GetItemState( RES_PARATR_NUMRULE,
//                                                    sal_False, &pItem ) &&
//                USHRT_MAX != (nRulePos = pDoc->FindNumRule(
//                                ((SwNumRuleItem*)pItem)->GetValue() )) &&
//                (pNumRule = pDoc->GetNumRuleTbl()[ nRulePos ])->IsAutoRule() )
            if ( MAXLEVEL > pStyle->nOutlineNo )
            {
                pColl = aTxtCollTbl.Get( (sal_uInt16)GetStyleTbl().GetCurKey() );
                if ( pColl )
                {
                    const SfxItemState eItemState =
                        pColl->GetItemState( RES_PARATR_NUMRULE, sal_False, &pItem );
                    if ( eItemState == SFX_ITEM_SET )
                    {
                        nRulePos = pDoc->FindNumRule( ((SwNumRuleItem*)pItem)->GetValue() );
                        if ( nRulePos != USHRT_MAX )
                        {
                            pNumRule = pDoc->GetNumRuleTbl()[ nRulePos ];
                            if ( pNumRule->IsAutoRule() &&
                                 pNumRule != pDoc->GetOutlineNumRule() )
                            {
                                pDoc->SetOutlineNumRule( *pNumRule );
                                pDoc->DelNumRule( pNumRule->GetName() );
                                // now pNumRule pointer is invalid !!!

                                // now decrement all position in the listtable, which will
                                // behind the doc-rule position
                                for( size_t n = aListArr.size(); n; )
                                {
                                    SwListEntry& rEntry = aListArr[ --n ];
                                    if( rEntry.nListDocPos == nRulePos )
                                        aListArr.erase( aListArr.begin()+n );
                                    else if( rEntry.nListDocPos > nRulePos )
                                        --rEntry.nListDocPos;
                                }
                                break;
                            }
                        }
                    }
                }
            }
            // <--

			pStyle->aAttrSet.ClearItem( FN_PARAM_NUM_LEVEL );

		} while( 0 != (pStyle = GetStyleTbl().Next()) );
	}

	SkipToken( -1 );		// die schliesende Klammer wird "oben" ausgewertet
}

SwNumRule* SwRTFParser::GetNumRuleOfListNo( long nListNo, sal_Bool bRemoveFromList )
{
	SwNumRule* pRet = 0;
	SwListEntry* pEntry;
	for( size_t n = aListArr.size(); n; )
		if( ( pEntry = &aListArr[ --n ])->nListNo == nListNo )
		{
			if( bRemoveFromList )
				aListArr.erase( aListArr.begin()+n );
			else
			{
				pEntry->bRuleUsed = sal_True;
				pRet = pDoc->GetNumRuleTbl()[ pEntry->nListDocPos ];
			}
			break;
		}
	return pRet;
}

void SwRTFParser::RemoveUnusedNumRule( SwNumRule* pRule )
{
	if( pRule )
	{
		for ( sal_uInt8 nLvl = 0; nLvl < MAXLEVEL; ++nLvl )
		{
			SwNumFmt& rNFmt = (SwNumFmt&)pRule->Get( nLvl );
			SwCharFmt* pCFmt = rNFmt.GetCharFmt();
			if( pCFmt )
			{
                rNFmt.ForgetCharFmt();
				if( !pCFmt->GetDepends() )
					pDoc->DelCharFmt( pCFmt );
			}
		}
		pDoc->DelNumRule( pRule->GetName() );
	}
#ifdef DBG_UTIL
	else
	{
		ASSERT( pRule, "NumRulePointer 0 kann nicht geloescht werden" );
	}
#endif
}

void SwRTFParser::RemoveUnusedNumRules()
{
	SwListEntry* pEntry;
	SvPtrarr aDelArr;
	size_t n;
	for( n = aListArr.size(); n; )
	{
		if( !( pEntry = &aListArr[ --n ])->bRuleUsed )
		{
			// really *NOT* used by anyone else?
			sal_Bool unused=sal_True;
            for(size_t j = 0;  j < aListArr.size();  ++j)
			{
				if (aListArr[n].nListNo==aListArr[j].nListNo)
					unused&=!aListArr[j].bRuleUsed;
			}
			if (unused)
			{
				void * p = pDoc->GetNumRuleTbl()[pEntry->nListDocPos];
				// dont delete named char formats
				if( USHRT_MAX == aDelArr.GetPos( p ) &&
					((SwNumRule*)p)->GetName().EqualsAscii( RTF_NUMRULE_NAME, 0,
									sizeof( RTF_NUMRULE_NAME )) )
					aDelArr.Insert( p, aDelArr.Count() );
			}
		}
	}

	for( n = aDelArr.Count(); n; )
	{
		SwNumRule* pDel = (SwNumRule*)aDelArr[ --n ];
		RemoveUnusedNumRule( pDel );
	}
}

const Font* SwRTFParser::FindFontOfItem( const SvxFontItem& rItem ) const
{
	SvxRTFFontTbl& rFntTbl = ((SwRTFParser*)this)->GetFontTbl();
	const Font* pFnt = rFntTbl.First();
	while( pFnt )
	{
		if( pFnt->GetFamily() == rItem.GetFamily() &&
			pFnt->GetName() == rItem.GetFamilyName() &&
			pFnt->GetStyleName() == rItem.GetStyleName() &&
			pFnt->GetPitch() == rItem.GetPitch() &&
			pFnt->GetCharSet() == rItem.GetCharSet() )
			return pFnt;

		pFnt = rFntTbl.Next();
	}
	return 0;
}



	// falls vollstaendige Numerierung an ist und das Zeichen davor ein
	// Punkt ist, dann will RTF den Punkt als Trenner zwischen den Ebenen
	// haben - das haben wir aber schon als default
	if( 1 < pCurNumFmt->GetIncludeUpperLevels() &&
		1 == pCurNumFmt->GetPrefix().Len() &&
		'.' == pCurNumFmt->GetPrefix().GetChar( 0 ) &&
		SVX_NUM_CHAR_SPECIAL != pCurNumFmt->GetNumberingType() )
		pCurNumFmt->SetPrefix( aEmptyStr );

	// falls das ein nicht numerierter Absatz mit ein Prefix-Text mit
	// einem Zeichen ist, dann setze den als Bulletzeichen
	if( pCurNumFmt->GetCharFmt() && SVX_NUM_NUMBER_NONE == pCurNumFmt->GetNumberingType() &&
		3 == nListNo && 1 == pCurNumFmt->GetPrefix().Len() )
	{
		SwCharFmt* pChFmt = pCurNumFmt->GetCharFmt();
		pCurNumFmt->SetNumberingType(SVX_NUM_CHAR_SPECIAL);
		pCurNumFmt->SetBulletFont( FindFontOfItem( pChFmt->GetFont() ) );

		pCurNumFmt->SetBulletChar( pCurNumFmt->GetPrefix().GetChar( 0 ) );
		pCurNumFmt->SetPrefix( aEmptyStr );

		// den Font oder sogar das gesamte CharFormat loeschen?
		if( SFX_ITEM_SET == pChFmt->GetItemState( RES_CHRATR_FONT, sal_False ))
		{
			if( 1 == pChFmt->GetAttrSet().Count() )
			{
				pCurNumFmt->SetCharFmt( 0 );
				pDoc->DelCharFmt( pChFmt );
			}
			else
                pChFmt->ResetFmtAttr( RES_CHRATR_FONT );
		}
	}

	SkipToken( -1 );		// die schliesende Klammer wird "oben" ausgewertet
    return pCurRule;
}


/* */

// dann noch die Ausgabe-Funktionen (nur fuer WinWord 97)

