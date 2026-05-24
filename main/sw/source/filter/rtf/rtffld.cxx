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

#include <ctype.h>
#include <hintids.hxx>

#ifndef _COM_SUN_STAR_I18N_SCRIPTTYPE_HDL_
#include <com/sun/star/i18n/ScriptType.hdl>
#endif
#ifndef _GRAPH_HXX //autogen
#include <vcl/graph.hxx>
#endif
#include <svl/urihelper.hxx>
#include <svtools/rtftoken.h>
#include <svl/zforlist.hxx>
#include <editeng/fontitem.hxx>
#include <editeng/fhgtitem.hxx>
#include <editeng/langitem.hxx>
#include <editeng/brkitem.hxx>
#include <fmtfld.hxx>
#include <fmtinfmt.hxx>
#include <swtypes.hxx>
#include <doc.hxx>
#include <pam.hxx>
#include <ndtxt.hxx>
#include <shellio.hxx>
#include <fldbas.hxx>
#include <swparrtf.hxx>
#include <txatbase.hxx>
#include <dbfld.hxx>
#include <usrfld.hxx>
#include <docufld.hxx>
#include <flddat.hxx>
#include <charfmt.hxx>
#ifndef _fmtruby_HXX
#include <fmtruby.hxx>
#endif
#include <breakit.hxx>
#include <reffld.hxx>
#include <SwStyleNameMapper.hxx>
#include <editeng/charhiddenitem.hxx>


// bestimme, ob es sich um ein IMPORT/TOC - Feld handelt.
// return:	0 - weder noch,
//			1 - TOC
//			2 - IMPORT
//			3 - INDEX
enum RTF_FLD_TYPES {
	RTFFLD_UNKNOWN = 0,
	RTFFLD_TOC,
	RTFFLD_IMPORT,
	RTFFLD_INDEX,
	RTFFLD_SYMBOL,
	RTFFLD_PAGE,
	RTFFLD_NUMPAGES,
	RTFFLD_DATE,
	RTFFLD_TIME,
	RTFFLD_DATA,
	RTFFLD_MERGEFLD,
	RTFFLD_HYPERLINK,
	RTFFLD_REF,
	RTFFLD_PAGEREF,
	RTFFLD_EQ,
    RTFFLD_INCLUDETEXT
};

sal_Unicode RtfFieldSwitch::GetSwitch( String& rParam )
{
	// beginnt ein Schalter?
	sal_Unicode c, cKey = 0;
	if( '\\' == (c = sParam.GetChar( nCurPos )) )
	{
		if( '\\' == ( c = sParam.GetChar( ++nCurPos )) )
			c = sParam.GetChar( ++nCurPos );

		cKey = c;

	// sicher den Original-String fuer die FeldNamen (User/Datenbank)
	String aSaveStr( rFieldStr );
	SwFieldType * pFldType;
	int nRet = _WhichFld(rFieldStr, aSaveStr);

    //Strip Mergeformat from fields
    xub_StrLen nPos=0;
    while (STRING_NOTFOUND != ( nPos = aSaveStr.SearchAscii("\\*", nPos)))
	{
        if (aSaveStr.EqualsIgnoreCaseAscii("MERGEFORMAT", nPos, 11))
        {
            xub_StrLen nNoDel = (nPos + 11 ) - nStartDel;
		    aSaveStr.Erase(nStartDel, nNoDel);
            nPos -= (nStartDel - nPos);
        }
	}

	nPos = 0;
	switch (nRet)
	{
    case RTFFLD_INCLUDETEXT:
        break;
	case RTFFLD_IMPORT:
		{
//JP 11.03.96: vertraegt sich nicht so ganz mit Internet!
//			  if( STRING_NOTFOUND != ( nPos = aSaveStr.Search( '.' )))
//				  aSaveStr.Erase( nPos+4 );

//			SkipGroup();		// ueberlese den Rest
		}
		break;

	case RTFFLD_NUMPAGES:
		{
			SwDocStatField aFld( (SwDocStatFieldType*)pDoc->GetSysFldType( RES_DOCSTATFLD ),
								  DS_PAGE, SVX_NUM_ARABIC );
			if( STRING_NOTFOUND != ( nPos = aSaveStr.SearchAscii( "\\*" )) )
			{
				nPos += 2;
				aSaveStr.Erase( 0, nPos );

				// steht jetzt geanu auf dem Format-Namen
				aFld.ChangeFormat( CheckNumberFmtStr( aSaveStr ));
			}
            pDoc->InsertPoolItem( *pPam, SwFmtFld( aFld ), 0 );
			SkipGroup();
		}
		break;

	case RTFFLD_PAGE:
		{
			pFldType = pDoc->GetSysFldType( RES_PAGENUMBERFLD );
			SwPageNumberField aPF( (SwPageNumberFieldType*)pFldType,
									PG_RANDOM, SVX_NUM_ARABIC);
			if( STRING_NOTFOUND != ( nPos = aSaveStr.SearchAscii( "\\*" )) )
			{
				nPos += 2;
                while ((nPos < aSaveStr.Len()) &&
                       (aSaveStr.GetChar(nPos) == ' '))
                { nPos++; }
				aSaveStr.Erase( 0, nPos );

				// steht jetzt geanu auf dem Format-Namen
				aPF.ChangeFormat( CheckNumberFmtStr( aSaveStr ));
			if( STRING_NOTFOUND == ( nPos = aSaveStr.SearchAscii( "\\@" )) )
			{
				// es fehlt die Format - Angabe: defaulten auf Datum
				pFldType = pDoc->GetSysFldType( RES_DATETIMEFLD );
                pDoc->InsertPoolItem( *pPam, SwFmtFld( SwDateTimeField(
                    static_cast<SwDateTimeFieldType*>(pFldType), DATEFLD)), 0);
			}
			else
			{
				// versuche aus dem Formatstring zu erkennen, ob es ein
				// Datum oder Zeit oder Datum & Zeit Field ist
				// nur das Format interressiert
				aSaveStr.Erase( 0, aSaveStr.Search( '\"' )+1 );
				// alles hinter dem Format interressiert auch nicht mehr.
				aSaveStr.Erase( aSaveStr.Search( '\"' ) );
				aSaveStr.SearchAndReplaceAscii( "AM", aEmptyStr );
				aSaveStr.SearchAndReplaceAscii( "PM", aEmptyStr );



void SwRTFParser::ReadXEField()
{
    bReadSwFly = false; //#it may be that any uses of this need to be removed and replaced
	int nNumOpenBrakets = 1;
	String sFieldStr;
	sal_uInt8 cCh;

    int nToken;
	while (nNumOpenBrakets && IsParserWorking())
    {
		switch (nToken = GetNextToken())
		{
		case '}':
			{
				--nNumOpenBrakets;

				if( sFieldStr.Len())
				{
                    String sXE(sFieldStr);
                    sXE.Insert('\"', 0);
                    sXE.Append('\"');

                    // we have to make sure the hidden text flag is not on
                    // otherwise the index will not see this index mark
                    SfxItemSet& rSet = GetAttrSet();
                    const SfxPoolItem* pItem;
                    if( SFX_ITEM_SET == rSet.GetItemState( RES_CHRATR_HIDDEN, sal_True, &pItem ) )
                    {
                        SvxCharHiddenItem aCharHidden(*(SvxCharHiddenItem*)pItem);
                        aCharHidden.SetValue(sal_False);
                        rSet.Put(aCharHidden);
                    }

                    sw::ms::ImportXE(*pDoc, *pPam, sXE);

                    sFieldStr.Erase();
				}
			}
			break;

		case '{':
			if( RTF_IGNOREFLAG != GetNextToken() )
				SkipToken( -1 );
			// Unknown und alle bekannten nicht ausgewerteten Gruppen
			// sofort ueberspringen
			else if( RTF_UNKNOWNCONTROL != GetNextToken() )
				SkipToken( -2 );
			else
			{
				// gleich herausfiltern
				ReadUnknownData();
				if( '}' != GetNextToken() )
					eState = SVPAR_ERROR;
				break;
			}
			++nNumOpenBrakets;
			break;

		case RTF_U:
			{
				if( nTokenValue )
					sFieldStr += (sal_Unicode)nTokenValue;
				else
					sFieldStr += aToken;
			}
			break;

		case RTF_LINE:			cCh = '\n';	goto INSINGLECHAR;
		case RTF_TAB:			cCh = '\t';	goto INSINGLECHAR;
		case RTF_SUBENTRYINDEX:	cCh = ':';	goto INSINGLECHAR;
		case RTF_EMDASH:		cCh = 151;	goto INSINGLECHAR;
		case RTF_ENDASH:		cCh = 150;	goto INSINGLECHAR;
		case RTF_BULLET:		cCh = 149;	goto INSINGLECHAR;
		case RTF_LQUOTE:		cCh = 145;	goto INSINGLECHAR;
		case RTF_RQUOTE:		cCh = 146;	goto INSINGLECHAR;
		case RTF_LDBLQUOTE:		cCh = 147;	goto INSINGLECHAR;
		case RTF_RDBLQUOTE:		cCh = 148;	goto INSINGLECHAR;
INSINGLECHAR:
			sFieldStr += ByteString::ConvertToUnicode( cCh,
                           					RTL_TEXTENCODING_MS_1252 );
			break;

		// kein Break, aToken wird als Text gesetzt
		case RTF_TEXTTOKEN:
			sFieldStr += aToken;
			break;

    	case RTF_BKMK_KEY:
    	case RTF_TC:
    	case RTF_NEXTFILE:
    	case RTF_TEMPLATE:
    	case RTF_SHPRSLT:
			SkipGroup();
			break;

        case RTF_PAR:
            sFieldStr.Append('\x0a');
            break;
        default:
            SvxRTFParser::NextToken( nToken );
            break;
        }
	}

	SkipToken( -1 );		// die schliesende Klammer wird "oben" ausgewertet
}


void SwRTFParser::ReadField()
{
    bReadSwFly = false; //#it may be that any uses of this need to be removed and replaced
	int nRet = 0;
	int nNumOpenBrakets = 1;		// die erste wurde schon vorher erkannt !!
	int bFldInst = sal_False, bFldRslt = sal_False;
	String sFieldStr, sFieldNm;
	sal_uInt8 cCh;

    int nToken;
	while (nNumOpenBrakets && IsParserWorking())
    {
		switch (nToken = GetNextToken())
		{
		case '}':
			{
				--nNumOpenBrakets;
				if( 1 != nNumOpenBrakets || !bFldInst )
					break;

				if( !bFldRslt )
				{
					// FieldInst vollstaendig eingelesen, was ist es denn?
					nRet = MakeFieldInst( sFieldStr );
					switch ( nRet )
					{
                    case RTFFLD_INCLUDETEXT:
					case RTFFLD_TOC:
					case RTFFLD_INDEX:
						// erstmal Index/Inhaltsverzeichniss ueberspringen
						// und als normalen Text einfuegen. Spaeter mal auch dem
						// SwPaM darum aufspannen.
						return ;

					case RTFFLD_IMPORT:
					case RTFFLD_HYPERLINK:
						sFieldNm = sFieldStr;
						break;
					}
					sFieldStr.Erase();
				}
				else if (RTFFLD_UNKNOWN == nRet)
				{
				    // FieldResult wurde eingelesen
					if (SwTxtNode* pTxtNd = pPam->GetPoint()->nNode.GetNode().GetTxtNode())
                    {
                        SwTxtAttr* const pFldAttr =
                            pTxtNd->GetTxtAttrForCharAt(
                                pPam->GetPoint()->nContent.GetIndex()-1 );

                        if (pFldAttr)
                        {
                            const SwField *pFld = pFldAttr->GetFmtFld().GetField();
                            SwFieldType *pTyp = pFld ? pFld->GetTyp() : 0;
                            ASSERT(pTyp->Which() == RES_USERFLD, "expected a user field");
                            if (pTyp->Which() == RES_USERFLD)
                            {
                                SwUserFieldType *pUsrTyp = (SwUserFieldType*)pTyp;
                                pUsrTyp->SetContent(sFieldStr);
                            }
                        }
                    }
				}
				else if( sFieldNm.Len() )
				{
					switch ( nRet )
					{
					case RTFFLD_IMPORT:
						// Grafik einfuegen
						InsPicture( sFieldNm );
						nRet = INT_MAX;
						break;
					case RTFFLD_HYPERLINK:
						if( sFieldStr.Len() )
						{
                            if(sNestedFieldStr.Len())
                                sFieldStr.Insert(sNestedFieldStr);

                            sNestedFieldStr.Erase();
							// im FieldStr steht der anzuzeigenden Text, im
                            pDoc->InsertString( *pPam, sFieldStr );

							String sTarget( sFieldNm.GetToken( 1, '\1' ));
							if( sTarget.Len() )
								sFieldNm.Erase( sFieldNm.Len() - sTarget.Len() -1 );

							// oder ueber den Stack setzen??
							pPam->SetMark();
							pPam->GetMark()->nContent -= sFieldStr.Len();
                            pDoc->InsertPoolItem( *pPam,
											SwFmtINetFmt( sFieldNm, sTarget ),
											nsSetAttrMode::SETATTR_DONTEXPAND );
							pPam->DeleteMark();
                            // #i117947#: insert result only once in case
                            // field result is followed by invalid tokens
                            sFieldStr.Erase();
						}
						break;
					}
				}
                else if(bNestedField)
                {
                    if(nRet == RTFFLD_PAGEREF)
                    {
                        // #17371 Nasty hack to get a pageref within a hyperlink working
                        sNestedFieldStr = sFieldStr;
                    }

                }

			}
			break;

		case '{':
			if( RTF_IGNOREFLAG != GetNextToken() )
				SkipToken( -1 );
			// Unknown und alle bekannten nicht ausgewerteten Gruppen
			// sofort ueberspringen
			else if( RTF_UNKNOWNCONTROL != GetNextToken() )
				SkipToken( -2 );
			else
			{
				// gleich herausfiltern
				ReadUnknownData();
				if( '}' != GetNextToken() )
					eState = SVPAR_ERROR;
				break;
			}
			++nNumOpenBrakets;
			break;

		case RTF_DATAFIELD:
			SkipGroup();
			break;

		case RTF_FIELD:
            bNestedField = true;
            ReadField();
			break;

		case RTF_FLDINST:
			bFldInst = sal_True;
			break;

		case RTF_FLDRSLT:
			bFldRslt = sal_True;
			break;

		case RTF_U:
			{
				if( nTokenValue )
					sFieldStr += (sal_Unicode)nTokenValue;
				else
					sFieldStr += aToken;
			}
			break;

		case RTF_LINE:			cCh = '\n';	goto INSINGLECHAR;
		case RTF_TAB:			cCh = '\t';	goto INSINGLECHAR;
		case RTF_SUBENTRYINDEX:	cCh = ':';	goto INSINGLECHAR;
		case RTF_EMDASH:		cCh = 151;	goto INSINGLECHAR;
		case RTF_ENDASH:		cCh = 150;	goto INSINGLECHAR;
		case RTF_BULLET:		cCh = 149;	goto INSINGLECHAR;
		case RTF_LQUOTE:		cCh = 145;	goto INSINGLECHAR;
		case RTF_RQUOTE:		cCh = 146;	goto INSINGLECHAR;
		case RTF_LDBLQUOTE:		cCh = 147;	goto INSINGLECHAR;
		case RTF_RDBLQUOTE:		cCh = 148;	goto INSINGLECHAR;
INSINGLECHAR:
			sFieldStr += ByteString::ConvertToUnicode( cCh,
                           					RTL_TEXTENCODING_MS_1252 );
			break;

		// kein Break, aToken wird als Text gesetzt
		case RTF_TEXTTOKEN:
			sFieldStr += aToken;
			break;

		case RTF_PICT:		// Pic-Daten einlesen!
			if( RTFFLD_IMPORT == nRet )
			{
				Graphic aGrf;
				SvxRTFPictureType aPicType;
				if( ReadBmpData( aGrf, aPicType ) )
				{
					InsPicture( sFieldNm, &aGrf, &aPicType );
					nRet = INT_MAX;
				}
				SkipGroup();
			}
			break;

    	case RTF_BKMK_KEY:
    	case RTF_XE:
    	case RTF_TC:
    	case RTF_NEXTFILE:
    	case RTF_TEMPLATE:
    	case RTF_SHPRSLT:
			SkipGroup();
			break;

    	case RTF_CS:
			// we write every time "EQ "
			if( bFldInst && 0 == sFieldStr.SearchAscii( "EQ " ))
			{
				// insert behind the EQ the "\*cs<NO> " string. This is utilize
				// in the MakeFieldInst
				String sTmp;
				(sTmp.AssignAscii( "\\* cs" )
					+= String::CreateFromInt32( nTokenValue )) += ' ';
				sFieldStr.Insert( sTmp, 3 );
			}
			break;
        case RTF_FFNAME:
        case RTF_FORMFIELD:
            break;
        case RTF_PAR:
            sFieldStr.Append('\x0a');
            break;
        default:
            SvxRTFParser::NextToken( nToken );
            break;
        }
	}

    // Grafik einfuegen
	if (RTFFLD_IMPORT == nRet && sFieldNm.Len())
		InsPicture( sFieldNm );

	SkipToken( -1 );		// die schliesende Klammer wird "oben" ausgewertet
}

/* vi:set tabstop=4 shiftwidth=4 expandtab: */
